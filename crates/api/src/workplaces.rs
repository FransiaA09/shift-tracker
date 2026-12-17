//! `/api/workplaces*` (T2.1): workplaces, their pay rules and their rate history.
//!
//! A rate applies from its `effective_from` date (Asia/Jerusalem) until the next one. The
//! minimum-wage warning compares against `crates/rules/params` via [`crate::minimum_wage`].

#![allow(clippy::missing_errors_doc)]

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use sqlx::{Row, Sqlite, SqliteConnection};

use crate::auth::handlers::{ApiError, ApiJson};
use crate::time::{format_date, local_date, parse_date, query_param};
use crate::{AppState, audit, minimum_wage, travel};

/// Upper bound on a monthly travel amount (input sanity only).
pub(crate) const MAX_TRAVEL_AGOROT: i64 = 10_000_000;
/// Upper bound on an hourly rate (input sanity only).
const MAX_RATE_AGOROT: i64 = 1_000_000;
/// Upper bound on a pay-rule percentage, in basis points (input sanity only).
const MAX_PERCENT_BP: i64 = 100_000;
/// A tier can start at most a week into the period.
const MAX_AFTER_MINUTES: i64 = 7 * 24 * 60;
const MAX_PAY_RULES: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleType {
    ShiftBased,
    DayFiveDay,
}

impl ScheduleType {
    fn as_str(self) -> &'static str {
        match self {
            Self::ShiftBased => "shift_based",
            Self::DayFiveDay => "day_five_day",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        match s {
            "shift_based" => Some(Self::ShiftBased),
            "day_five_day" => Some(Self::DayFiveDay),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PayRuleKind {
    DailyOvertime,
    WeeklyOvertime,
    RestDay,
    RestOvertime,
    Night,
    Holiday,
}

impl PayRuleKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::DailyOvertime => "daily_overtime",
            Self::WeeklyOvertime => "weekly_overtime",
            Self::RestDay => "rest_day",
            Self::RestOvertime => "rest_overtime",
            Self::Night => "night",
            Self::Holiday => "holiday",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        match s {
            "daily_overtime" => Some(Self::DailyOvertime),
            "weekly_overtime" => Some(Self::WeeklyOvertime),
            "rest_day" => Some(Self::RestDay),
            "rest_overtime" => Some(Self::RestOvertime),
            "night" => Some(Self::Night),
            "holiday" => Some(Self::Holiday),
            _ => None,
        }
    }

    fn has_tier_start(self) -> bool {
        matches!(
            self,
            Self::DailyOvertime | Self::WeeklyOvertime | Self::RestOvertime
        )
    }
}

/// The weekly rest window in local time (contract term): days 0 = Sunday .. 6 = Saturday,
/// minutes 0..1439, end exclusive, may wrap past Saturday. Null on a workplace = the whole
/// Saturday.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RestWindow {
    pub start_day: i64,
    pub start_minute: i64,
    pub end_day: i64,
    pub end_minute: i64,
}

impl RestWindow {
    fn is_valid(&self) -> bool {
        let day = 0..=6;
        let minute = 0..=1439;
        day.contains(&self.start_day)
            && day.contains(&self.end_day)
            && minute.contains(&self.start_minute)
            && minute.contains(&self.end_minute)
            && (self.start_day, self.start_minute) != (self.end_day, self.end_minute)
    }
}

/// Distinguishes an absent field (keep) from an explicit `null` (clear).
#[allow(clippy::option_option)]
fn present<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

/// One editable overtime tier or premium. Kinds absent from the list use the law's defaults
/// from crates/rules/params. Mapping onto the engine (`shift_rules::PayOverrides`):
/// - `daily_overtime`: the overtime tiers, in order. `after_minutes` counts overtime minutes
///   of the day (the first tier starts at 0, starts strictly increase); `percent_bp` is the
///   tier's rate (12 500 = 125 %).
/// - `weekly_overtime` (at most one): `after_minutes` is the weekly standard; `percent_bp`
///   is stored but unused (weekly excess is paid at the daily tiers).
/// - `rest_day` (at most one): rate for minutes in the weekly rest.
/// - `rest_overtime`: overtime tiers inside the rest window, same shape as `daily_overtime`.
/// - `night` (at most one): premium added to minutes in the night window.
/// - `holiday` (at most one): stored; not used by the engine yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PayRule {
    pub kind: PayRuleKind,
    /// Tier start or weekly standard in minutes (overtime kinds only; null otherwise).
    #[serde(default)]
    pub after_minutes: Option<i64>,
    pub percent_bp: i64,
}

/// A workplace as returned by the API (flat JSON flags, as in docs/api-contract.md).
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Serialize)]
pub struct Workplace {
    pub id: i64,
    pub name: String,
    pub colour: String,
    pub schedule_type: ScheduleType,
    pub week_days: i64,
    pub start_date: String,
    pub daily_standard_minutes: Option<i64>,
    pub daily_standard_before_rest_minutes: Option<i64>,
    pub rest_window: Option<RestWindow>,
    pub weekly_counts_all_hours: bool,
    /// Regular minutes of a night shift before overtime; null = the law (7 h).
    pub night_day_standard_minutes: Option<i64>,
    pub travel_enabled: bool,
    /// The travel amount in force today (from the travel history; 0 when none).
    pub travel_monthly_agorot: i64,
    pub ni_enabled: bool,
    pub health_enabled: bool,
    /// Shift-work tax credit (D12); off unless the owner enables it.
    pub shift_work_credit_enabled: bool,
    /// Main employer (form 101): credit points are claimed here. At most one workplace.
    pub main_employer: bool,
    pub archived: bool,
    pub current_rate_agorot: Option<i64>,
    pub below_minimum_wage: bool,
    pub pay_rules: Vec<PayRule>,
}

/// Body of `POST /api/workplaces` and `PUT /api/workplaces/{id}`.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkplaceInput {
    pub name: String,
    pub colour: String,
    pub schedule_type: ScheduleType,
    pub week_days: i64,
    pub start_date: String,
    #[serde(default)]
    pub daily_standard_minutes: Option<i64>,
    /// The four contract terms: absent = keep (defaults on create); `null` = the law.
    #[serde(default, deserialize_with = "present")]
    #[allow(clippy::option_option)]
    pub daily_standard_before_rest_minutes: Option<Option<i64>>,
    #[serde(default, deserialize_with = "present")]
    #[allow(clippy::option_option)]
    pub rest_window: Option<Option<RestWindow>>,
    #[serde(default)]
    pub weekly_counts_all_hours: Option<bool>,
    #[serde(default, deserialize_with = "present")]
    #[allow(clippy::option_option)]
    pub night_day_standard_minutes: Option<Option<i64>>,
    pub travel_enabled: bool,
    /// Absent: keep (0 on create). On create a positive amount starts the travel history at
    /// `start_date`; on update a different amount is written to the history from the first
    /// day of the current month (or the in-force entry's date when that is later).
    #[serde(default)]
    pub travel_monthly_agorot: Option<i64>,
    pub ni_enabled: bool,
    pub health_enabled: bool,
    /// Absent: keep (false on create).
    #[serde(default)]
    pub shift_work_credit_enabled: Option<bool>,
    /// Absent: keep (false on create). `true` clears the flag on every other workplace.
    #[serde(default)]
    pub main_employer: Option<bool>,
    /// Absent: keep the current rules (none on create). Present: replace them all.
    #[serde(default)]
    pub pay_rules: Option<Vec<PayRule>>,
}

#[allow(clippy::struct_excessive_bools)]
struct Valid {
    name: String,
    colour: String,
    schedule_type: ScheduleType,
    week_days: i64,
    start_date: String,
    daily_standard_minutes: Option<i64>,
    /// `None` = keep (absent in the body).
    #[allow(clippy::option_option)]
    daily_standard_before_rest_minutes: Option<Option<i64>>,
    #[allow(clippy::option_option)]
    rest_window: Option<Option<RestWindow>>,
    weekly_counts_all_hours: Option<bool>,
    #[allow(clippy::option_option)]
    night_day_standard_minutes: Option<Option<i64>>,
    travel_enabled: bool,
    travel_monthly_agorot: Option<i64>,
    ni_enabled: bool,
    health_enabled: bool,
    shift_work_credit_enabled: Option<bool>,
    main_employer: Option<bool>,
    pay_rules: Option<Vec<PayRule>>,
}

pub(crate) fn valid_year(d: Date) -> bool {
    (1950..=2100).contains(&d.year())
}

impl WorkplaceInput {
    fn validate(self) -> Result<Valid, ApiError> {
        let name = self.name.trim().to_owned();
        if !(1..=100).contains(&name.chars().count()) {
            return Err(ApiError::InvalidInput("invalid_name"));
        }
        let c = self.colour.as_bytes();
        if c.len() != 7 || c[0] != b'#' || !c[1..].iter().all(u8::is_ascii_hexdigit) {
            return Err(ApiError::InvalidInput("invalid_colour"));
        }
        let week_ok = match self.schedule_type {
            ScheduleType::ShiftBased => matches!(self.week_days, 5 | 6),
            ScheduleType::DayFiveDay => self.week_days == 5,
        };
        if !week_ok {
            return Err(ApiError::InvalidInput("invalid_week_days"));
        }
        let start = parse_date(&self.start_date)
            .filter(|d| valid_year(*d))
            .ok_or(ApiError::InvalidInput("invalid_date"))?;
        if self
            .daily_standard_minutes
            .is_some_and(|m| !(1..=1440).contains(&m))
        {
            return Err(ApiError::InvalidInput("invalid_daily_standard"));
        }
        if self
            .daily_standard_before_rest_minutes
            .flatten()
            .is_some_and(|m| !(1..=1440).contains(&m))
        {
            return Err(ApiError::InvalidInput("invalid_daily_standard"));
        }
        if self
            .night_day_standard_minutes
            .flatten()
            .is_some_and(|m| !(1..=1440).contains(&m))
        {
            return Err(ApiError::InvalidInput("invalid_daily_standard"));
        }
        if self.rest_window.flatten().is_some_and(|w| !w.is_valid()) {
            return Err(ApiError::InvalidInput("invalid_rest_window"));
        }
        if self
            .travel_monthly_agorot
            .is_some_and(|a| !(0..=MAX_TRAVEL_AGOROT).contains(&a))
        {
            return Err(ApiError::InvalidInput("invalid_amount"));
        }
        if let Some(rules) = &self.pay_rules {
            let bad = rules.len() > MAX_PAY_RULES
                || rules.iter().any(|r| {
                    !(0..=MAX_PERCENT_BP).contains(&r.percent_bp)
                        || match (r.kind.has_tier_start(), r.after_minutes) {
                            (true, Some(m)) => !(0..=MAX_AFTER_MINUTES).contains(&m),
                            (true, None) | (false, Some(_)) => true,
                            (false, None) => false,
                        }
                });
            let tiers_bad = [PayRuleKind::DailyOvertime, PayRuleKind::RestOvertime]
                .iter()
                .any(|kind| {
                    let tiers: Vec<i64> = rules
                        .iter()
                        .filter(|r| r.kind == *kind)
                        .filter_map(|r| r.after_minutes)
                        .collect();
                    tiers.first().is_some_and(|first| *first != 0)
                        || tiers.windows(2).any(|w| w[0] >= w[1])
                });
            let duplicated = [
                PayRuleKind::WeeklyOvertime,
                PayRuleKind::RestDay,
                PayRuleKind::Night,
                PayRuleKind::Holiday,
            ]
            .iter()
            .any(|k| rules.iter().filter(|r| r.kind == *k).count() > 1);
            if bad || tiers_bad || duplicated {
                return Err(ApiError::InvalidInput("invalid_pay_rule"));
            }
        }
        Ok(Valid {
            name,
            colour: self.colour.to_ascii_lowercase(),
            schedule_type: self.schedule_type,
            week_days: self.week_days,
            start_date: format_date(start),
            daily_standard_minutes: self.daily_standard_minutes,
            daily_standard_before_rest_minutes: self.daily_standard_before_rest_minutes,
            rest_window: self.rest_window,
            weekly_counts_all_hours: self.weekly_counts_all_hours,
            night_day_standard_minutes: self.night_day_standard_minutes,
            travel_enabled: self.travel_enabled,
            travel_monthly_agorot: self.travel_monthly_agorot,
            ni_enabled: self.ni_enabled,
            health_enabled: self.health_enabled,
            shift_work_credit_enabled: self.shift_work_credit_enabled,
            main_employer: self.main_employer,
            pay_rules: self.pay_rules,
        })
    }
}

/// Today in the display zone.
pub(crate) fn today(state: &AppState) -> Result<Date, ApiError> {
    local_date(state.clock.now()).ok_or(ApiError::Internal)
}

/// Parses a workplace id from the path; anything but a positive integer is "not found".
pub fn parse_id(raw: &str) -> Result<i64, ApiError> {
    raw.parse::<i64>()
        .ok()
        .filter(|id| *id > 0)
        .ok_or(ApiError::NotFound("workplace_not_found"))
}

/// The shared column list, as a macro so queries stay `&'static str` (`concat!`).
macro_rules! select_workplace {
    () => {
        "SELECT w.id, w.name, w.colour, w.schedule_type, w.week_days, \
     w.start_date, w.daily_standard_minutes, w.daily_standard_before_rest_minutes, \
     w.rest_window_start_day, w.rest_window_start_minute, w.rest_window_end_day, \
     w.rest_window_end_minute, w.weekly_counts_all_hours, w.night_day_standard_minutes, \
     w.travel_enabled, \
     coalesce((SELECT t.monthly_amount_agorot FROM travel_history t WHERE t.workplace_id = w.id \
        AND t.effective_from <= ?1 ORDER BY t.effective_from DESC LIMIT 1), 0) AS travel_now, \
     w.ni_enabled, w.health_enabled, w.shift_work_credit_enabled, w.tax_main_employer, \
     w.archived_at IS NOT NULL AS archived, \
     (SELECT r.hourly_rate_agorot FROM rate_history r WHERE r.workplace_id = w.id \
        AND r.effective_from <= ?1 ORDER BY r.effective_from DESC LIMIT 1) AS current_rate \
     FROM workplace w"
    };
}

fn from_row(row: &sqlx::sqlite::SqliteRow, today: Date) -> Result<Workplace, sqlx::Error> {
    let schedule: String = row.try_get("schedule_type")?;
    let current: Option<i64> = row.try_get("current_rate")?;
    let window: (Option<i64>, Option<i64>, Option<i64>, Option<i64>) = (
        row.try_get("rest_window_start_day")?,
        row.try_get("rest_window_start_minute")?,
        row.try_get("rest_window_end_day")?,
        row.try_get("rest_window_end_minute")?,
    );
    let rest_window = match window {
        (Some(start_day), Some(start_minute), Some(end_day), Some(end_minute)) => {
            Some(RestWindow {
                start_day,
                start_minute,
                end_day,
                end_minute,
            })
        }
        _ => None,
    };
    Ok(Workplace {
        id: row.try_get("id")?,
        name: row.try_get("name")?,
        colour: row.try_get("colour")?,
        schedule_type: ScheduleType::parse(&schedule)
            .ok_or_else(|| sqlx::Error::Decode("unknown schedule_type".into()))?,
        week_days: row.try_get("week_days")?,
        start_date: row.try_get("start_date")?,
        daily_standard_minutes: row.try_get("daily_standard_minutes")?,
        daily_standard_before_rest_minutes: row.try_get("daily_standard_before_rest_minutes")?,
        rest_window,
        weekly_counts_all_hours: row.try_get("weekly_counts_all_hours")?,
        night_day_standard_minutes: row.try_get("night_day_standard_minutes")?,
        travel_enabled: row.try_get("travel_enabled")?,
        travel_monthly_agorot: row.try_get("travel_now")?,
        ni_enabled: row.try_get("ni_enabled")?,
        health_enabled: row.try_get("health_enabled")?,
        shift_work_credit_enabled: row.try_get("shift_work_credit_enabled")?,
        main_employer: row.try_get("tax_main_employer")?,
        archived: row.try_get("archived")?,
        current_rate_agorot: current,
        below_minimum_wage: current.is_some_and(|r| minimum_wage::is_below(r, today)),
        pay_rules: Vec::new(),
    })
}

async fn pay_rules(
    conn: &mut SqliteConnection,
    workplace_id: Option<i64>,
) -> Result<Vec<(i64, PayRule)>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT workplace_id, kind, after_minutes, percent_bp FROM pay_rule \
         WHERE ?1 IS NULL OR workplace_id = ?1 ORDER BY workplace_id, kind, sort_order",
    )
    .bind(workplace_id)
    .fetch_all(&mut *conn)
    .await?;
    rows.iter()
        .map(|r| {
            let kind: String = r.try_get("kind")?;
            Ok((
                r.try_get("workplace_id")?,
                PayRule {
                    kind: PayRuleKind::parse(&kind)
                        .ok_or_else(|| sqlx::Error::Decode("unknown pay_rule kind".into()))?,
                    after_minutes: r.try_get("after_minutes")?,
                    percent_bp: r.try_get("percent_bp")?,
                },
            ))
        })
        .collect()
}

/// Loads one workplace, or `None`.
pub(crate) async fn load(
    conn: &mut SqliteConnection,
    id: i64,
    today: Date,
) -> Result<Option<Workplace>, sqlx::Error> {
    let row = sqlx::query(concat!(select_workplace!(), " WHERE w.id = ?2"))
        .bind(format_date(today))
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?;
    let Some(row) = row else { return Ok(None) };
    let mut wp = from_row(&row, today)?;
    wp.pay_rules = pay_rules(conn, Some(id))
        .await?
        .into_iter()
        .map(|(_, r)| r)
        .collect();
    Ok(Some(wp))
}

/// True when the workplace exists.
///
/// # Errors
/// Database errors.
pub async fn exists<'e, E>(exec: E, id: i64) -> Result<bool, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = Sqlite>,
{
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM workplace WHERE id = ?1")
        .bind(id)
        .fetch_one(exec)
        .await?;
    Ok(n > 0)
}

async fn replace_pay_rules(
    conn: &mut SqliteConnection,
    id: i64,
    rules: &[PayRule],
    now: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM pay_rule WHERE workplace_id = ?1")
        .bind(id)
        .execute(&mut *conn)
        .await?;
    let mut order: std::collections::BTreeMap<&str, i64> = std::collections::BTreeMap::new();
    for rule in rules {
        let slot = order.entry(rule.kind.as_str()).or_insert(0);
        sqlx::query(
            "INSERT INTO pay_rule (workplace_id, kind, after_minutes, percent_bp, sort_order, \
             created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
        )
        .bind(id)
        .bind(rule.kind.as_str())
        .bind(rule.after_minutes)
        .bind(rule.percent_bp)
        .bind(*slot)
        .bind(now)
        .execute(&mut *conn)
        .await?;
        *slot += 1;
    }
    Ok(())
}

/// Writes the contract terms present in the body; absent ones keep their value.
async fn write_contract_terms(
    conn: &mut SqliteConnection,
    id: i64,
    v: &Valid,
) -> Result<(), sqlx::Error> {
    let keep_before_rest = v.daily_standard_before_rest_minutes.is_none();
    let keep_window = v.rest_window.is_none();
    let w = v.rest_window.flatten();
    sqlx::query(
        "UPDATE workplace SET \
         daily_standard_before_rest_minutes = CASE WHEN ?2 THEN daily_standard_before_rest_minutes ELSE ?3 END, \
         rest_window_start_day = CASE WHEN ?4 THEN rest_window_start_day ELSE ?5 END, \
         rest_window_start_minute = CASE WHEN ?4 THEN rest_window_start_minute ELSE ?6 END, \
         rest_window_end_day = CASE WHEN ?4 THEN rest_window_end_day ELSE ?7 END, \
         rest_window_end_minute = CASE WHEN ?4 THEN rest_window_end_minute ELSE ?8 END, \
         weekly_counts_all_hours = coalesce(?9, weekly_counts_all_hours), \
         night_day_standard_minutes = CASE WHEN ?10 THEN night_day_standard_minutes ELSE ?11 END, \
         shift_work_credit_enabled = coalesce(?12, shift_work_credit_enabled), \
         travel_monthly_amount_agorot = coalesce(?13, travel_monthly_amount_agorot) \
         WHERE id = ?1",
    )
    .bind(id)
    .bind(keep_before_rest)
    .bind(v.daily_standard_before_rest_minutes.flatten())
    .bind(keep_window)
    .bind(w.map(|w| w.start_day))
    .bind(w.map(|w| w.start_minute))
    .bind(w.map(|w| w.end_day))
    .bind(w.map(|w| w.end_minute))
    .bind(v.weekly_counts_all_hours)
    .bind(v.night_day_standard_minutes.is_none())
    .bind(v.night_day_standard_minutes.flatten())
    .bind(v.shift_work_credit_enabled)
    .bind(v.travel_monthly_agorot)
    .execute(&mut *conn)
    .await?;
    if let Some(main) = v.main_employer {
        if main {
            sqlx::query("UPDATE workplace SET tax_main_employer = 0 WHERE id <> ?1")
                .bind(id)
                .execute(&mut *conn)
                .await?;
        }
        sqlx::query("UPDATE workplace SET tax_main_employer = ?2 WHERE id = ?1")
            .bind(id)
            .bind(main)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

fn snapshot<T: Serialize>(value: &T) -> Option<serde_json::Value> {
    serde_json::to_value(value).ok()
}

/// `GET /api/workplaces`: every workplace, archived ones included and flagged.
pub async fn list(State(state): State<AppState>) -> Result<Json<Vec<Workplace>>, ApiError> {
    let today = today(&state)?;
    let mut conn = state.pool.acquire().await?;
    let rows = sqlx::query(concat!(select_workplace!(), " ORDER BY w.id"))
        .bind(format_date(today))
        .fetch_all(&mut *conn)
        .await?;
    let mut out = rows
        .iter()
        .map(|r| from_row(r, today))
        .collect::<Result<Vec<_>, _>>()?;
    for (wid, rule) in pay_rules(&mut conn, None).await? {
        if let Some(wp) = out.iter_mut().find(|w| w.id == wid) {
            wp.pay_rules.push(rule);
        }
    }
    Ok(Json(out))
}

/// `POST /api/workplaces` → 201 `Workplace`.
pub async fn create(
    State(state): State<AppState>,
    ApiJson(body): ApiJson<WorkplaceInput>,
) -> Result<Response, ApiError> {
    let v = body.validate()?;
    let now = state.clock.now();
    let today = today(&state)?;
    let mut tx = state.pool.begin().await?;
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO workplace (name, colour, schedule_type, week_days, daily_standard_minutes, \
         start_date, ni_enabled, health_enabled, travel_enabled, created_at, updated_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10) RETURNING id",
    )
    .bind(&v.name)
    .bind(&v.colour)
    .bind(v.schedule_type.as_str())
    .bind(v.week_days)
    .bind(v.daily_standard_minutes)
    .bind(&v.start_date)
    .bind(v.ni_enabled)
    .bind(v.health_enabled)
    .bind(v.travel_enabled)
    .bind(now)
    .fetch_one(&mut *tx)
    .await?;
    write_contract_terms(&mut tx, id, &v).await?;
    if let Some(amount) = v.travel_monthly_agorot.filter(|a| *a > 0) {
        let start = parse_date(&v.start_date).ok_or(ApiError::Internal)?;
        travel::write(&mut tx, id, start, amount, now).await?;
    }
    replace_pay_rules(&mut tx, id, v.pay_rules.as_deref().unwrap_or(&[]), now).await?;
    let wp = load(&mut tx, id, today).await?.ok_or(ApiError::Internal)?;
    audit::record(
        &mut *tx,
        audit::Entry {
            at: now,
            entity: "workplace",
            entity_id: Some(id.to_string()),
            action: "create",
            before: None,
            after: snapshot(&wp),
        },
    )
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(wp)).into_response())
}

/// `PUT /api/workplaces/{id}` → `Workplace`. Same body as create.
pub async fn update(
    State(state): State<AppState>,
    Path(raw_id): Path<String>,
    ApiJson(body): ApiJson<WorkplaceInput>,
) -> Result<Json<Workplace>, ApiError> {
    let id = parse_id(&raw_id)?;
    let v = body.validate()?;
    let now = state.clock.now();
    let today = today(&state)?;
    let mut tx = state.pool.begin().await?;
    let before = load(&mut tx, id, today)
        .await?
        .ok_or(ApiError::NotFound("workplace_not_found"))?;
    sqlx::query(
        "UPDATE workplace SET name = ?1, colour = ?2, schedule_type = ?3, week_days = ?4, \
         daily_standard_minutes = ?5, start_date = ?6, ni_enabled = ?7, health_enabled = ?8, \
         travel_enabled = ?9, updated_at = max(?10, created_at) WHERE id = ?11",
    )
    .bind(&v.name)
    .bind(&v.colour)
    .bind(v.schedule_type.as_str())
    .bind(v.week_days)
    .bind(v.daily_standard_minutes)
    .bind(&v.start_date)
    .bind(v.ni_enabled)
    .bind(v.health_enabled)
    .bind(v.travel_enabled)
    .bind(now)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    write_contract_terms(&mut tx, id, &v).await?;
    if let Some(amount) = v
        .travel_monthly_agorot
        .filter(|a| *a != before.travel_monthly_agorot)
    {
        let first = today.first_of_month();
        let from = match travel::in_force(&mut tx, id, today).await? {
            Some((date, _)) if date > first => date,
            _ => first,
        };
        travel::write(&mut tx, id, from, amount, now).await?;
    }
    if let Some(rules) = &v.pay_rules {
        replace_pay_rules(&mut tx, id, rules, now).await?;
    }
    let after = load(&mut tx, id, today).await?.ok_or(ApiError::Internal)?;
    audit::record(
        &mut *tx,
        audit::Entry {
            at: now,
            entity: "workplace",
            entity_id: Some(id.to_string()),
            action: "update",
            before: snapshot(&before),
            after: snapshot(&after),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(after))
}

async fn set_archived(state: &AppState, raw_id: &str, archive: bool) -> Result<Response, ApiError> {
    let id = parse_id(raw_id)?;
    let now = state.clock.now();
    let mut tx = state.pool.begin().await?;
    if !exists(&mut *tx, id).await? {
        return Err(ApiError::NotFound("workplace_not_found"));
    }
    // Idempotent: archiving an archived workplace keeps the first archive time.
    let sql = if archive {
        "UPDATE workplace SET archived_at = max(?1, created_at), updated_at = max(?1, created_at) \
         WHERE id = ?2 AND archived_at IS NULL"
    } else {
        "UPDATE workplace SET archived_at = NULL, updated_at = max(?1, created_at) \
         WHERE id = ?2 AND archived_at IS NOT NULL"
    };
    let changed = sqlx::query(sql)
        .bind(now)
        .bind(id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if changed > 0 {
        audit::record(
            &mut *tx,
            audit::Entry {
                at: now,
                entity: "workplace",
                entity_id: Some(id.to_string()),
                action: if archive { "archive" } else { "unarchive" },
                before: None,
                after: None,
            },
        )
        .await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// `POST /api/workplaces/{id}/archive` → 204 (idempotent).
pub async fn archive(
    State(state): State<AppState>,
    Path(raw_id): Path<String>,
) -> Result<Response, ApiError> {
    set_archived(&state, &raw_id, true).await
}

/// `POST /api/workplaces/{id}/unarchive` → 204 (idempotent).
pub async fn unarchive(
    State(state): State<AppState>,
    Path(raw_id): Path<String>,
) -> Result<Response, ApiError> {
    set_archived(&state, &raw_id, false).await
}

/// One rate-history entry.
#[derive(Debug, Clone, Serialize)]
pub struct Rate {
    pub effective_from: String,
    pub hourly_rate_agorot: i64,
    /// Below the minimum wage in force on `effective_from`.
    pub below_minimum_wage: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RateInput {
    pub effective_from: String,
    pub hourly_rate_agorot: i64,
}

fn rate(effective_from: String, hourly_rate_agorot: i64) -> Rate {
    let below =
        parse_date(&effective_from).is_some_and(|d| minimum_wage::is_below(hourly_rate_agorot, d));
    Rate {
        effective_from,
        hourly_rate_agorot,
        below_minimum_wage: below,
    }
}

/// `GET /api/workplaces/{id}/rates` → `Rate[]`, oldest first.
pub async fn list_rates(
    State(state): State<AppState>,
    Path(raw_id): Path<String>,
) -> Result<Json<Vec<Rate>>, ApiError> {
    let id = parse_id(&raw_id)?;
    if !exists(&state.pool, id).await? {
        return Err(ApiError::NotFound("workplace_not_found"));
    }
    let rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT effective_from, hourly_rate_agorot FROM rate_history \
         WHERE workplace_id = ?1 ORDER BY effective_from",
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(rows.into_iter().map(|(d, r)| rate(d, r)).collect()))
}

/// Writes the rate for `(id, effective_from)` and returns the updated workplace.
/// `must_exist`: refuse with 404 `rate_not_found` when no rate has that date (PATCH).
async fn write_rate(
    state: &AppState,
    id: i64,
    date: Date,
    hourly_rate_agorot: i64,
    must_exist: bool,
) -> Result<Workplace, ApiError> {
    if !(1..=MAX_RATE_AGOROT).contains(&hourly_rate_agorot) {
        return Err(ApiError::InvalidInput("invalid_amount"));
    }
    let effective_from = format_date(date);
    let now = state.clock.now();
    let today = today(state)?;
    let mut tx = state.pool.begin().await?;
    if !exists(&mut *tx, id).await? {
        return Err(ApiError::NotFound("workplace_not_found"));
    }
    let before: Option<i64> = sqlx::query_scalar(
        "SELECT hourly_rate_agorot FROM rate_history WHERE workplace_id = ?1 AND effective_from = ?2",
    )
    .bind(id)
    .bind(&effective_from)
    .fetch_optional(&mut *tx)
    .await?;
    if must_exist && before.is_none() {
        return Err(ApiError::NotFound("rate_not_found"));
    }
    if before != Some(hourly_rate_agorot) {
        sqlx::query(
            "INSERT INTO rate_history (workplace_id, effective_from, hourly_rate_agorot, created_at) \
             VALUES (?1, ?2, ?3, ?4) ON CONFLICT (workplace_id, effective_from) \
             DO UPDATE SET hourly_rate_agorot = excluded.hourly_rate_agorot",
        )
        .bind(id)
        .bind(&effective_from)
        .bind(hourly_rate_agorot)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        audit::record(
            &mut *tx,
            audit::Entry {
                at: now,
                entity: "rate_history",
                entity_id: Some(format!("{id}/{effective_from}")),
                action: if before.is_some() { "update" } else { "create" },
                before: before.map(|r| serde_json::json!({ "hourly_rate_agorot": r })),
                after: snapshot(&rate(effective_from.clone(), hourly_rate_agorot)),
            },
        )
        .await?;
    }
    let wp = load(&mut tx, id, today).await?.ok_or(ApiError::Internal)?;
    tx.commit().await?;
    Ok(wp)
}

/// `POST /api/workplaces/{id}/rates` `{effective_from, hourly_rate_agorot}` → 201 with the
/// updated `Workplace`. Idempotent per `(workplace, effective_from)`: posting an existing date
/// replaces its rate.
pub async fn put_rate(
    State(state): State<AppState>,
    Path(raw_id): Path<String>,
    ApiJson(body): ApiJson<RateInput>,
) -> Result<Response, ApiError> {
    let id = parse_id(&raw_id)?;
    let date = parse_date(&body.effective_from)
        .filter(|d| valid_year(*d))
        .ok_or(ApiError::InvalidInput("invalid_date"))?;
    let wp = write_rate(&state, id, date, body.hourly_rate_agorot, false).await?;
    Ok((StatusCode::CREATED, Json(wp)).into_response())
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RatePatch {
    pub hourly_rate_agorot: i64,
}

/// `PATCH /api/workplaces/{id}/rates/{effective_from}` `{hourly_rate_agorot}` → 200 with the
/// updated `Workplace`, or 404 `rate_not_found`.
pub async fn patch_rate(
    State(state): State<AppState>,
    Path((raw_id, raw_date)): Path<(String, String)>,
    ApiJson(body): ApiJson<RatePatch>,
) -> Result<Json<Workplace>, ApiError> {
    let id = parse_id(&raw_id)?;
    let date = parse_date(&raw_date).ok_or(ApiError::NotFound("rate_not_found"))?;
    write_rate(&state, id, date, body.hourly_rate_agorot, true)
        .await
        .map(Json)
}

/// `DELETE /api/workplaces/{id}/rates/{effective_from}` → 204, or 404 `rate_not_found`.
pub async fn delete_rate(
    State(state): State<AppState>,
    Path((raw_id, raw_date)): Path<(String, String)>,
) -> Result<Response, ApiError> {
    let id = parse_id(&raw_id)?;
    let date = parse_date(&raw_date).ok_or(ApiError::NotFound("rate_not_found"))?;
    let effective_from = format_date(date);
    let now = state.clock.now();
    let mut tx = state.pool.begin().await?;
    let before: Option<i64> = sqlx::query_scalar(
        "DELETE FROM rate_history WHERE workplace_id = ?1 AND effective_from = ?2 \
         RETURNING hourly_rate_agorot",
    )
    .bind(id)
    .bind(&effective_from)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(before) = before else {
        return Err(ApiError::NotFound("rate_not_found"));
    };
    audit::record(
        &mut *tx,
        audit::Entry {
            at: now,
            entity: "rate_history",
            entity_id: Some(format!("{id}/{effective_from}")),
            action: "delete",
            before: Some(serde_json::json!({ "hourly_rate_agorot": before })),
            after: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// `GET /api/minimum-wage[?date=YYYY-MM-DD]` → the minimum wage in force (default: today),
/// or 404 `not_found` when the parameters hold no figure for that date.
pub async fn get_minimum_wage(
    State(state): State<AppState>,
    axum::extract::RawQuery(query): axum::extract::RawQuery,
) -> Result<Json<minimum_wage::MinimumWage>, ApiError> {
    let date = match query_param(query.as_deref(), "date") {
        Some(raw) => parse_date(raw).ok_or(ApiError::InvalidInput("invalid_query"))?,
        None => today(&state)?,
    };
    minimum_wage::on(date)
        .map(Json)
        .ok_or(ApiError::NotFound("not_found"))
}
