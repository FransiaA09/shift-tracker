//! `GET /api/totals` (T2.6): gross totals computed by `crates/rules` (ADR-0004). This module
//! only loads rows and maps them onto the engine's types; it computes no pay itself.
//! Every amount is an estimate (הערכה).

#![allow(clippy::missing_errors_doc)]

use axum::Json;
use axum::extract::{RawQuery, State};
use serde::Serialize;
use shift_rules::{
    Bucket, BucketKind, Date, OvertimeTier, PayOverrides, RateBp, RateChange, RestWindow,
    ScheduleType, ShiftInput, TotalsRequest, Warning, WeekTime, WeekType, Weekday, WorkplaceRules,
};
use sqlx::Row;

use crate::auth::handlers::ApiError;
use crate::time::{DISPLAY_ZONE, format_date, format_month, parse_date, query_param};
use crate::{AppState, minimum_wage};

/// Longest period for one totals request, in days (from/to form).
const MAX_PERIOD_DAYS: i64 = 366;

#[derive(Debug, Serialize)]
pub struct Totals {
    /// `YYYY-MM` when asked by month, otherwise null.
    pub month: Option<String>,
    pub from: String,
    pub to: String,
    pub workplaces: Vec<WorkplaceTotals>,
    pub combined: Combined,
    pub params_version: String,
    pub unverified_params: Vec<String>,
    pub warnings: Vec<Warning>,
}

#[derive(Debug, Serialize)]
pub struct WorkplaceTotals {
    pub workplace_id: i64,
    pub worked_minutes: i64,
    pub regular_minutes: i64,
    /// Every bucket whose kind is not `regular`.
    pub overtime_minutes: Vec<OvertimeBucket>,
    pub gross_agorot: i64,
    /// Bonuses of the months inside the period (a separate line; not part of `gross_agorot`).
    pub bonus_agorot: i64,
    pub weeks: Vec<Week>,
    pub days: Vec<Day>,
}

#[derive(Debug, Serialize)]
pub struct OvertimeBucket {
    /// `overtime`, `rest_day` or `rest_day_overtime`.
    pub kind: BucketKind,
    pub rate_bp: u32,
    pub minutes: i64,
}

#[derive(Debug, Serialize)]
pub struct Week {
    pub week_start: String,
    pub worked_minutes: i64,
    pub gross_agorot: i64,
}

#[derive(Debug, Serialize)]
pub struct Day {
    pub date: String,
    pub worked_minutes: i64,
    pub gross_agorot: i64,
    pub night_work: bool,
    pub hourly_rate_agorot: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct Combined {
    pub worked_minutes: i64,
    pub gross_agorot: i64,
    pub bonus_agorot: i64,
    /// Per work week, all workplaces together (sums of the engine's week totals).
    pub weeks: Vec<Week>,
}

fn overtime(buckets: &[Bucket]) -> Vec<OvertimeBucket> {
    buckets
        .iter()
        .filter(|b| b.kind != BucketKind::Regular)
        .map(|b| OvertimeBucket {
            kind: b.kind,
            rate_bp: b.rate_bp.0,
            minutes: b.minutes.0,
        })
        .collect()
}

/// Day 0 = Sunday .. 6 = Saturday (the stored convention) to a weekday.
fn weekday(day: i64) -> Result<Weekday, ApiError> {
    Ok(match day {
        0 => Weekday::Sunday,
        1 => Weekday::Monday,
        2 => Weekday::Tuesday,
        3 => Weekday::Wednesday,
        4 => Weekday::Thursday,
        5 => Weekday::Friday,
        6 => Weekday::Saturday,
        _ => return Err(ApiError::Internal),
    })
}

fn week_time(day: Option<i64>, minute: Option<i64>) -> Result<Option<WeekTime>, ApiError> {
    match (day, minute) {
        (Some(d), Some(m)) => Ok(Some(WeekTime {
            weekday: weekday(d)?,
            minute_of_day: m,
        })),
        _ => Ok(None),
    }
}

fn bp(value: i64) -> Result<RateBp, ApiError> {
    u32::try_from(value)
        .map(RateBp)
        .map_err(|_| ApiError::Internal)
}

/// Parses `month=YYYY-MM`, or `from` and `to` dates.
fn period(query: Option<&str>) -> Result<(Option<String>, Date, Date), ApiError> {
    let bad = || ApiError::InvalidInput("invalid_query");
    if let Some(month) = query_param(query, "month") {
        let b = month.as_bytes();
        if b.len() != 7 || b[4] != b'-' {
            return Err(bad());
        }
        let first = parse_date(&format!("{month}-01")).ok_or_else(bad)?;
        let (from, to) =
            shift_rules::month_range(first.year(), first.month()).map_err(|_| bad())?;
        return Ok((Some(month.to_owned()), from, to));
    }
    let from = query_param(query, "from")
        .and_then(parse_date)
        .ok_or_else(bad)?;
    let to = query_param(query, "to")
        .and_then(parse_date)
        .ok_or_else(bad)?;
    let days = to.since(from).map_err(|_| bad())?.get_days();
    if to < from || i64::from(days) >= MAX_PERIOD_DAYS {
        return Err(bad());
    }
    Ok((None, from, to))
}

/// Bonus sums per workplace for the months that lie wholly inside `from..=to` (for
/// `?month=` that is exactly the month), so adjacent ranges never count a bonus twice.
pub(crate) async fn bonuses(
    state: &AppState,
    from: Date,
    to: Date,
) -> Result<std::collections::BTreeMap<i64, i64>, ApiError> {
    let first = if from.day() == 1 {
        from
    } else {
        from.last_of_month()
            .tomorrow()
            .map_err(|_| ApiError::Internal)?
    };
    let last = if to == to.last_of_month() {
        to
    } else {
        to.first_of_month()
            .yesterday()
            .map_err(|_| ApiError::Internal)?
    };
    if first > last {
        return Ok(std::collections::BTreeMap::new());
    }
    let rows: Vec<(i64, i64)> = sqlx::query_as(
        "SELECT workplace_id, sum(amount_agorot) FROM bonus \
         WHERE deleted_at IS NULL AND month BETWEEN ?1 AND ?2 GROUP BY workplace_id",
    )
    .bind(format_month(first))
    .bind(format_month(last))
    .fetch_all(&state.pool)
    .await?;
    Ok(rows.into_iter().collect())
}

async fn load_workplaces(state: &AppState) -> Result<Vec<(WorkplaceRules, bool)>, ApiError> {
    let holidays = crate::holidays::rest_blocks();
    let rows = sqlx::query(
        "SELECT id, schedule_type, week_days, daily_standard_minutes, \
         daily_standard_before_rest_minutes, rest_window_start_day, rest_window_start_minute, \
         rest_window_end_day, rest_window_end_minute, weekly_counts_all_hours, \
         night_day_standard_minutes, archived_at IS NOT NULL AS archived \
         FROM workplace ORDER BY id",
    )
    .fetch_all(&state.pool)
    .await?;
    let rates: Vec<(i64, String, i64)> =
        sqlx::query_as("SELECT workplace_id, effective_from, hourly_rate_agorot FROM rate_history")
            .fetch_all(&state.pool)
            .await?;
    let rules: Vec<(i64, String, Option<i64>, i64)> = sqlx::query_as(
        "SELECT workplace_id, kind, after_minutes, percent_bp FROM pay_rule \
         ORDER BY workplace_id, kind, sort_order",
    )
    .fetch_all(&state.pool)
    .await?;

    let mut out = Vec::with_capacity(rows.len());
    for row in &rows {
        let id: i64 = row.try_get("id")?;
        let schedule: String = row.try_get("schedule_type")?;
        let schedule = match schedule.as_str() {
            "day_five_day" => ScheduleType::DayFiveDay,
            _ => ScheduleType::ShiftBased,
        };
        let week_days: i64 = row.try_get("week_days")?;
        let week = if week_days == 6 {
            WeekType::SixDay
        } else {
            WeekType::FiveDay
        };
        let mut wp = WorkplaceRules::new(id, schedule, week);
        let start = week_time(
            row.try_get("rest_window_start_day")?,
            row.try_get("rest_window_start_minute")?,
        )?;
        let end = week_time(
            row.try_get("rest_window_end_day")?,
            row.try_get("rest_window_end_minute")?,
        )?;
        if let (Some(start), Some(end)) = (start, end) {
            wp.rest_window = Some(RestWindow { start, end });
        }
        let mut o = PayOverrides {
            daily_standard_minutes: row.try_get("daily_standard_minutes")?,
            daily_standard_before_rest_minutes: row
                .try_get("daily_standard_before_rest_minutes")?,
            weekly_counts_all_hours: row.try_get("weekly_counts_all_hours")?,
            night_day_standard_minutes: row.try_get("night_day_standard_minutes")?,
            ..PayOverrides::default()
        };
        let mut tiers = Vec::new();
        let mut rest_tiers = Vec::new();
        for (_, kind, after, percent) in rules.iter().filter(|r| r.0 == id) {
            match kind.as_str() {
                "daily_overtime" => tiers.push(OvertimeTier {
                    after_overtime_minutes: after.unwrap_or(0),
                    rate_bp: bp(*percent)?,
                }),
                "weekly_overtime" => o.weekly_standard_minutes = *after,
                "rest_overtime" => rest_tiers.push(OvertimeTier {
                    after_overtime_minutes: after.unwrap_or(0),
                    rate_bp: bp(*percent)?,
                }),
                "rest_day" => o.rest_day_rate_bp = Some(bp(*percent)?),
                "night" => o.night_premium_bp = Some(bp(*percent)?),
                _ => {} // holiday: not used by the engine yet.
            }
        }
        if !tiers.is_empty() {
            o.overtime_tiers = Some(tiers);
        }
        if !rest_tiers.is_empty() {
            o.rest_overtime_tiers = Some(rest_tiers);
        }
        wp.overrides = o;
        wp.rates = rates
            .iter()
            .filter(|r| r.0 == id)
            .filter_map(|(_, from, agorot)| {
                parse_date(from).map(|d| RateChange {
                    effective_from: d,
                    hourly_rate: shift_rules::Agorot(*agorot),
                })
            })
            .collect();
        wp.holidays.clone_from(&holidays);
        out.push((wp, row.try_get("archived")?));
    }
    Ok(out)
}

/// Loads the workplaces and the closed shifts around `from..=to` and runs the engine: the same
/// path for `/api/totals` and `/api/estimate`. Workplaces are in id order, with their archived
/// flag, matching `PeriodTotals::workplaces`.
pub(crate) async fn compute(
    state: &AppState,
    from: Date,
    to: Date,
) -> Result<(shift_rules::PeriodTotals, Vec<(WorkplaceRules, bool)>), ApiError> {
    let params = minimum_wage::params().ok_or(ApiError::Internal)?;
    let (lo, hi) =
        shift_rules::shift_query_range(DISPLAY_ZONE, from, to).map_err(|e| engine_error(&e))?;
    let workplaces = load_workplaces(state).await?;
    let rows: Vec<(i64, i64, i64, i64, i64)> = sqlx::query_as(
        "SELECT workplace_id, start_utc, end_utc, break_minutes, pay_adjustment_bp FROM shift \
         WHERE deleted_at IS NULL AND end_utc IS NOT NULL AND start_utc >= ?1 AND start_utc < ?2 \
         ORDER BY start_utc, id",
    )
    .bind(lo)
    .bind(hi)
    .fetch_all(&state.pool)
    .await?;
    let shifts = rows
        .into_iter()
        .map(|(workplace_id, start_utc, end_utc, break_minutes, adj)| {
            Ok(ShiftInput {
                workplace_id,
                start_utc,
                end_utc,
                break_minutes,
                pay_adjustment_bp: i32::try_from(adj).map_err(|_| ApiError::Internal)?,
            })
        })
        .collect::<Result<Vec<_>, ApiError>>()?;
    let rules: Vec<WorkplaceRules> = workplaces.iter().map(|(w, _)| w.clone()).collect();
    let totals = shift_rules::compute_totals(
        params,
        &TotalsRequest {
            time_zone: DISPLAY_ZONE,
            from,
            to,
            workplaces: &rules,
            shifts: &shifts,
        },
    )
    .map_err(|e| engine_error(&e))?;
    Ok((totals, workplaces))
}

/// `GET /api/totals?month=YYYY-MM` (or `?from=YYYY-MM-DD&to=YYYY-MM-DD`, at most 366 days).
/// Only closed, non-deleted shifts count; the running shift is skipped. Archived workplaces
/// appear only when they have work or a bonus in the period.
#[allow(clippy::too_many_lines)] // a flat load -> engine -> map pipeline; splitting adds no clarity
pub async fn get(
    State(state): State<AppState>,
    RawQuery(query): RawQuery,
) -> Result<Json<Totals>, ApiError> {
    let (month, from, to) = period(query.as_deref())?;
    let (totals, workplaces) = compute(&state, from, to).await?;
    let bonus = bonuses(&state, from, to).await?;
    let bonus_of = |id: i64| bonus.get(&id).copied().unwrap_or(0);
    let bonus_total = bonus
        .values()
        .try_fold(0_i64, |acc, b| acc.checked_add(*b))
        .ok_or(ApiError::Internal)?;

    let out = totals
        .workplaces
        .iter()
        .zip(workplaces.iter())
        .filter(|(t, (_, archived))| {
            !*archived || t.worked_minutes.0 > 0 || bonus_of(t.workplace_id) > 0
        })
        .map(|(t, _)| WorkplaceTotals {
            workplace_id: t.workplace_id,
            worked_minutes: t.worked_minutes.0,
            regular_minutes: t.regular_minutes.0,
            overtime_minutes: overtime(&t.buckets),
            gross_agorot: t.gross_agorot.0,
            bonus_agorot: bonus_of(t.workplace_id),
            weeks: t
                .weeks
                .iter()
                .map(|w| Week {
                    week_start: format_date(w.week_start),
                    worked_minutes: w.worked_minutes.0,
                    gross_agorot: w.gross_agorot.0,
                })
                .collect(),
            days: t
                .days
                .iter()
                .map(|d| Day {
                    date: format_date(d.date),
                    worked_minutes: d.worked_minutes.0,
                    gross_agorot: d.gross_agorot.0,
                    night_work: d.night_work,
                    hourly_rate_agorot: d.hourly_rate_agorot.map(|a| a.0),
                })
                .collect(),
        })
        .collect();

    let mut weeks: std::collections::BTreeMap<Date, (i64, i64)> = std::collections::BTreeMap::new();
    for w in totals.workplaces.iter().flat_map(|t| t.weeks.iter()) {
        let e = weeks.entry(w.week_start).or_default();
        e.0 =
            e.0.checked_add(w.worked_minutes.0)
                .ok_or(ApiError::Internal)?;
        e.1 =
            e.1.checked_add(w.gross_agorot.0)
                .ok_or(ApiError::Internal)?;
    }
    let weeks = weeks
        .into_iter()
        .map(|(d, (m, g))| Week {
            week_start: format_date(d),
            worked_minutes: m,
            gross_agorot: g,
        })
        .collect();

    Ok(Json(Totals {
        month,
        from: format_date(from),
        to: format_date(to),
        workplaces: out,
        combined: Combined {
            worked_minutes: totals.combined.worked_minutes.0,
            gross_agorot: totals.combined.gross_agorot.0,
            bonus_agorot: bonus_total,
            weeks,
        },
        params_version: totals.params_version,
        unverified_params: totals.unverified_params,
        warnings: totals.warnings,
    }))
}

pub(crate) fn engine_error(err: &shift_rules::RulesError) -> ApiError {
    tracing::error!(error = %err, "totals engine failed");
    ApiError::Internal
}
