//! Gross wages (T2.6, rules side): prices the hours engine's work days with
//! the rate history and sums them per week, per workplace and combined.
//!
//! Rounding (the only rounding step in this module):
//! a work day's gross is
//! `Σ minutes × hourly_rate_agorot × rate_bp × (10 000 + adjustment_bp)`
//! divided by `60 × 10 000 × 10 000`, computed exactly in `i128` and
//! rounded **once per work day**, half up (the numerator is never negative).
//! Week, month, workplace and combined totals are exact sums of work-day
//! amounts, so they always add up.
//!
//! Gross here is wages from hours only; travel and bonuses are added by the
//! monthly calculation (docs/plan.md step 3), not here.

use std::collections::BTreeMap;

use jiff::civil::Date;
use serde::Serialize;

use crate::error::RulesError;
use crate::money::{Agorot, Minutes};
use crate::params::ParamsFile;
use crate::worktime::{
    BASE_RATE_BP, Bucket, Chunk, RateChange, ShiftInput, Warning, Workday, WorkplaceRules,
    buckets_of, classify,
};

/// Denominator of the per-day pricing: minutes per hour × two basis-point
/// factors (tier rate and pay adjustment).
const PRICE_DENOMINATOR: i128 = 60 * 10_000 * 10_000;

/// Work days, priced, for every shift given.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WorkdayReport {
    /// Sorted by workplace input order, then date.
    pub days: Vec<Workday>,
    pub warnings: Vec<Warning>,
    /// Parameter paths used whose entry is not `verified` (UI banner).
    pub unverified_params: Vec<String>,
}

/// The rate in force on `date`: the latest change with `effective_from <= date`.
#[must_use]
pub fn rate_on(rates: &[RateChange], date: Date) -> Option<Agorot> {
    rates
        .iter()
        .filter(|r| r.effective_from <= date)
        .max_by_key(|r| r.effective_from)
        .map(|r| r.hourly_rate)
}

/// Prices chunks of one work day at `hourly` (see the module rounding rule).
pub(crate) fn price_day(chunks: &[Chunk], hourly: Agorot) -> Result<Agorot, RulesError> {
    let mut numerator: i128 = 0;
    for c in chunks {
        let factor = i128::from(BASE_RATE_BP.0) + i128::from(c.adjustment_bp);
        let term = i128::from(c.minutes)
            .checked_mul(i128::from(hourly.0))
            .and_then(|v| v.checked_mul(i128::from(c.rate_bp.0)))
            .and_then(|v| v.checked_mul(factor))
            .ok_or(RulesError::OutOfRange)?;
        numerator = numerator.checked_add(term).ok_or(RulesError::OutOfRange)?;
    }
    let rounded = (numerator + PRICE_DENOMINATOR / 2).div_euclid(PRICE_DENOMINATOR);
    i64::try_from(rounded)
        .map(Agorot)
        .map_err(|_| RulesError::OutOfRange)
}

/// Classifies and prices every shift. Pure.
///
/// # Errors
///
/// Any [`RulesError`]: unknown time zone, invalid shift or workplace,
/// missing or malformed parameter, overflow.
pub fn compute_workdays(
    params: &ParamsFile,
    time_zone_name: &str,
    workplaces: &[WorkplaceRules],
    shifts: &[ShiftInput],
) -> Result<WorkdayReport, RulesError> {
    let classified = classify(params, time_zone_name, workplaces, shifts)?;
    let mut warnings = classified.warnings;
    let mut days = classified.days;
    for day in &mut days {
        let wp = workplaces
            .iter()
            .find(|w| w.id == day.workplace_id)
            .ok_or(RulesError::OutOfRange)?;
        match rate_on(&wp.rates, day.date) {
            Some(rate) => {
                day.hourly_rate_agorot = Some(rate);
                day.gross_agorot = price_day(&day.chunks, rate)?;
            }
            None => warnings.push(Warning::MissingRate {
                workplace_id: wp.id,
                date: day.date,
            }),
        }
    }
    Ok(WorkdayReport {
        days,
        warnings,
        unverified_params: classified.unverified.into_iter().collect(),
    })
}

/// Input of [`compute_totals`].
#[derive(Debug, Clone, Copy)]
pub struct TotalsRequest<'a> {
    /// Display zone, `Asia/Jerusalem`.
    pub time_zone: &'a str,
    /// First local date of the period (inclusive).
    pub from: Date,
    /// Last local date of the period (inclusive).
    pub to: Date,
    pub workplaces: &'a [WorkplaceRules],
    /// Closed shifts whose start lies in [`crate::shift_query_range`]; more
    /// is harmless, fewer under-counts weekly overtime.
    pub shifts: &'a [ShiftInput],
}

/// Totals of one work week (only its days inside the period).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WeekTotals {
    pub week_start: Date,
    pub worked_minutes: Minutes,
    pub gross_agorot: Agorot,
}

/// Totals of one workplace over the period.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WorkplaceTotals {
    pub workplace_id: i64,
    pub worked_minutes: Minutes,
    /// Minutes of the `regular` bucket kind.
    pub regular_minutes: Minutes,
    /// All buckets (regular, overtime, rest day), sorted by kind then rate.
    pub buckets: Vec<Bucket>,
    pub gross_agorot: Agorot,
    pub weeks: Vec<WeekTotals>,
    pub days: Vec<Workday>,
}

/// All workplaces together (D5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CombinedTotals {
    pub worked_minutes: Minutes,
    pub gross_agorot: Agorot,
}

/// Gross totals for a period. Every amount is an estimate (הערכה).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PeriodTotals {
    pub from: Date,
    pub to: Date,
    /// In the order of [`TotalsRequest::workplaces`], including workplaces
    /// with no work in the period (zeros).
    pub workplaces: Vec<WorkplaceTotals>,
    pub combined: CombinedTotals,
    pub params_version: String,
    pub unverified_params: Vec<String>,
    /// Findings about days inside the period.
    pub warnings: Vec<Warning>,
}

/// Gross totals per week, workplace and combined for `from..=to`. Pure.
///
/// # Errors
///
/// [`RulesError::InvalidPeriod`] if `from > to`; otherwise as
/// [`compute_workdays`].
pub fn compute_totals(
    params: &ParamsFile,
    request: &TotalsRequest<'_>,
) -> Result<PeriodTotals, RulesError> {
    if request.from > request.to {
        return Err(RulesError::InvalidPeriod);
    }
    let in_period = |d: Date| request.from <= d && d <= request.to;
    let report = compute_workdays(
        params,
        request.time_zone,
        request.workplaces,
        request.shifts,
    )?;

    let mut workplaces = Vec::with_capacity(request.workplaces.len());
    let mut combined = CombinedTotals {
        worked_minutes: Minutes(0),
        gross_agorot: Agorot(0),
    };
    for wp in request.workplaces {
        let days: Vec<Workday> = report
            .days
            .iter()
            .filter(|d| d.workplace_id == wp.id && in_period(d.date))
            .cloned()
            .collect();
        let totals = workplace_totals(wp.id, days)?;
        combined.worked_minutes.0 = add(combined.worked_minutes.0, totals.worked_minutes.0)?;
        combined.gross_agorot.0 = add(combined.gross_agorot.0, totals.gross_agorot.0)?;
        workplaces.push(totals);
    }

    Ok(PeriodTotals {
        from: request.from,
        to: request.to,
        workplaces,
        combined,
        params_version: params.meta.version.clone(),
        unverified_params: report.unverified_params,
        warnings: report
            .warnings
            .into_iter()
            .filter(|w| match w {
                Warning::WeeklyOvertimeOverLegalMaximum { week_start, .. } => {
                    // A week touching the period.
                    request.from <= add_week(*week_start) && *week_start <= request.to
                }
                other => in_period(other.date()),
            })
            .collect(),
    })
}

fn add_week(date: Date) -> Date {
    crate::clock::add_days(date, 6).unwrap_or(date)
}

fn add(a: i64, b: i64) -> Result<i64, RulesError> {
    a.checked_add(b).ok_or(RulesError::OutOfRange)
}

fn workplace_totals(workplace_id: i64, days: Vec<Workday>) -> Result<WorkplaceTotals, RulesError> {
    let mut worked = 0;
    let mut gross = 0;
    let mut weeks: BTreeMap<Date, (i64, i64)> = BTreeMap::new();
    let mut chunks = Vec::new();
    for d in &days {
        worked = add(worked, d.worked_minutes.0)?;
        gross = add(gross, d.gross_agorot.0)?;
        let w = weeks.entry(d.week_start).or_default();
        w.0 = add(w.0, d.worked_minutes.0)?;
        w.1 = add(w.1, d.gross_agorot.0)?;
        chunks.extend_from_slice(&d.chunks);
    }
    let buckets = buckets_of(&chunks);
    let regular = buckets
        .iter()
        .filter(|b| b.kind == crate::worktime::BucketKind::Regular)
        .map(|b| b.minutes.0)
        .sum();
    Ok(WorkplaceTotals {
        workplace_id,
        worked_minutes: Minutes(worked),
        regular_minutes: Minutes(regular),
        buckets,
        gross_agorot: Agorot(gross),
        weeks: weeks
            .into_iter()
            .map(|(week_start, (m, g))| WeekTotals {
                week_start,
                worked_minutes: Minutes(m),
                gross_agorot: Agorot(g),
            })
            .collect(),
        days,
    })
}

/// The statutory minimum hourly wage (182-hour month) in force on `date`,
/// for the "rate below the minimum wage" warning (T2.1).
///
/// # Errors
///
/// [`RulesError::MissingParameter`] or [`RulesError::BadParameter`].
pub fn minimum_hourly_wage(params: &ParamsFile, date: Date) -> Result<Agorot, RulesError> {
    let path = "minimum_wage.hourly_182";
    let day = date.to_string();
    let entry = params
        .entries("minimum_wage", "hourly_182")
        .and_then(|entries| {
            entries.iter().rev().find(|e| {
                e.effective_from
                    .as_deref()
                    .is_some_and(|f| f <= day.as_str())
            })
        })
        .ok_or_else(|| RulesError::MissingParameter {
            path: path.to_owned(),
            date: day.clone(),
        })?;
    entry.value_agorot().map_err(|_| RulesError::BadParameter {
        path: path.to_owned(),
    })
}
