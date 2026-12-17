//! `GET /api/estimate` and `GET /api/estimate/year` (T3.2–T3.4): the net-income **estimate**
//! (הערכה), never tax advice. This module only gathers stored inputs and hands them to
//! `crates/rules` (ADR-0004); it computes no tax, contribution or pay itself.
//!
//! Inputs per workplace and month (`shift_rules::WorkplaceMonth`):
//! - `hours_gross`: the engine's gross for the month, by the same path as `/api/totals?month=`
//!   (closed, non-deleted shifts only).
//! - `bonuses`: the month's non-deleted bonuses.
//! - `travel_amount`: the travel-history entry in force on the month's last day, only while the
//!   workplace's `travel_enabled` is on (else 0).
//! - `work_days`: the engine's work days in the month with worked minutes (a night shift counts
//!   on the date it started), used only for the travel cap.
//! - `deduct`: the workplace's `ni_enabled` / `health_enabled`.
//!
//! A workplace enters a month only with hours, a bonus or a work day in it (Inference: travel is
//! not paid for a month with no work; archived workplaces follow the same rule).
//!
//! Credit points come from `tax_profile` for the month's year. When the owner has not entered
//! them, no tax figure is produced: the estimates are `null`, `missing_inputs` lists
//! `"credit_points"`, and the gathered `inputs` are still returned (no guess of a point count).
//!
//! Models (D5): `combined_estimate` is the main estimate. `per_employer_estimate` is the
//! comparison view, present only when a workplace is marked `main_employer`; every other
//! workplace is a secondary employer without tax coordination (`max_rate`; no coordination flag
//! is stored). The main workplace is included with zero pay if it had no work that month.

#![allow(clippy::missing_errors_doc)]

use axum::Json;
use axum::extract::{RawQuery, State};
use serde::Serialize;
use shift_rules::{
    AnnualLiabilityEstimate, CombinedModel, CreditPoints, Date, DeductionFlags, IncomeTaxParams,
    MonthEstimate, MonthTaxRecord, MonthlyNetParams, MonthlyTaxModel, PerEmployerModel, RulesError,
    SecondaryWithholding, TaxPeriod, WorkplaceMonth,
};

use crate::auth::handlers::ApiError;
use crate::time::{format_month, parse_month, query_param};
use crate::{AppState, minimum_wage, totals, travel, workplaces};

/// Input name listed in `missing_inputs` when the year has no credit points.
const MISSING_CREDIT_POINTS: &str = "credit_points";
/// Years the tax profile accepts.
const FIRST_YEAR: i16 = 2000;

/// How the per-employer comparison was set up.
#[derive(Debug, Serialize)]
pub struct PerEmployerSetup {
    pub main_workplace_id: i64,
    /// Always `max_rate` for now (no coordination flag is stored).
    pub secondary: SecondaryWithholding,
}

/// `GET /api/estimate?month=YYYY-MM`.
#[derive(Debug, Serialize)]
pub struct MonthResponse {
    pub month: String,
    pub tax_year: i16,
    /// Null when not entered for `tax_year`.
    pub credit_points_hundredths: Option<i64>,
    /// Inputs the owner still has to enter before tax can be estimated (`"credit_points"`).
    pub missing_inputs: Vec<&'static str>,
    /// The workplaces that entered the month, in id order: what the models received.
    pub inputs: Vec<WorkplaceMonth>,
    /// The main estimate (D5 combined model); null while inputs are missing.
    pub combined_estimate: Option<MonthEstimate>,
    /// Comparison view; null without a main employer or while inputs are missing.
    pub per_employer_estimate: Option<MonthEstimate>,
    pub per_employer_setup: Option<PerEmployerSetup>,
    pub params_version: String,
    pub unverified_params: Vec<String>,
}

/// One month of the year view (combined model).
#[derive(Debug, Serialize)]
pub struct YearMonth {
    pub month: String,
    pub gross: i64,
    pub taxable_income: i64,
    pub income_tax: i64,
    pub national_insurance: i64,
    pub health_tax: i64,
    pub total_deductions: i64,
    pub net: i64,
}

/// `GET /api/estimate/year?year=YYYY`.
#[derive(Debug, Serialize)]
pub struct YearResponse {
    pub year: i16,
    pub credit_points_hundredths: Option<i64>,
    pub missing_inputs: Vec<&'static str>,
    /// January to December, or to the current month for the current year; empty while inputs
    /// are missing.
    pub months: Vec<YearMonth>,
    /// Annual-liability estimate against the months' combined withholding; null while inputs
    /// are missing.
    pub annual_estimate: Option<AnnualLiabilityEstimate>,
    pub params_version: String,
    pub unverified_params: Vec<String>,
}

/// What one month gathers from the database before any estimate.
pub(crate) struct MonthData {
    pub(crate) first: Date,
    pub(crate) inputs: Vec<WorkplaceMonth>,
    /// Main employer id and its deduction flags.
    main: Option<(i64, DeductionFlags)>,
    pub(crate) unverified: Vec<String>,
    /// Worked minutes per workplace in `inputs` (same order).
    pub(crate) worked_minutes: Vec<i64>,
}

pub(crate) fn rules_error(err: &RulesError) -> ApiError {
    match err {
        RulesError::MissingParameter { .. } => ApiError::InvalidInput("params_not_available"),
        other => totals::engine_error(other),
    }
}

pub(crate) fn merge(into: &mut Vec<String>, from: &[String]) {
    for p in from {
        if !into.contains(p) {
            into.push(p.clone());
        }
    }
}

pub(crate) async fn credit_points(state: &AppState, year: i16) -> Result<Option<i64>, ApiError> {
    Ok(
        sqlx::query_scalar("SELECT credit_points_hundredths FROM tax_profile WHERE tax_year = ?1")
            .bind(year)
            .fetch_optional(&state.pool)
            .await?,
    )
}

pub(crate) fn points(hundredths: i64) -> Result<CreditPoints, ApiError> {
    u32::try_from(hundredths)
        .map(CreditPoints::from_hundredths)
        .map_err(|_| ApiError::Internal)
}

pub(crate) async fn month_data(state: &AppState, first: Date) -> Result<MonthData, ApiError> {
    let (from, to) = shift_rules::month_range(first.year(), first.month())
        .map_err(|_| ApiError::InvalidInput("invalid_query"))?;
    let (period, _) = totals::compute(state, from, to).await?;
    let bonus = totals::bonuses(state, from, to).await?;
    let flags: Vec<(i64, bool, bool, bool, bool)> = sqlx::query_as(
        "SELECT id, ni_enabled, health_enabled, travel_enabled, tax_main_employer \
         FROM workplace ORDER BY id",
    )
    .fetch_all(&state.pool)
    .await?;
    let mut conn = state.pool.acquire().await?;
    let mut inputs = Vec::new();
    let mut worked_minutes = Vec::new();
    let mut main = None;
    for t in &period.workplaces {
        let Some(&(id, ni, health, travel_on, is_main)) =
            flags.iter().find(|f| f.0 == t.workplace_id)
        else {
            return Err(ApiError::Internal);
        };
        let deduct = DeductionFlags {
            national_insurance: ni,
            health_tax: health,
        };
        if is_main {
            main = Some((id, deduct));
        }
        let bonuses = bonus.get(&id).copied().unwrap_or(0);
        let work_days = t.days.iter().filter(|d| d.worked_minutes.0 > 0).count();
        if t.gross_agorot.0 == 0 && bonuses == 0 && work_days == 0 {
            continue;
        }
        let travel_amount = if travel_on {
            travel::in_force(&mut conn, id, to)
                .await?
                .map_or(0, |(_, amount)| amount)
        } else {
            0
        };
        inputs.push(WorkplaceMonth {
            workplace_id: id,
            hours_gross: t.gross_agorot,
            bonuses: shift_rules::Agorot(bonuses),
            travel_amount: shift_rules::Agorot(travel_amount),
            work_days: u32::try_from(work_days).map_err(|_| ApiError::Internal)?,
            deduct,
        });
        worked_minutes.push(t.worked_minutes.0);
    }
    Ok(MonthData {
        first,
        inputs,
        main,
        unverified: period.unverified_params,
        worked_minutes,
    })
}

/// The combined estimate alone (the monthly PDF's model).
pub(crate) fn combined(data: &MonthData, credit: CreditPoints) -> Result<MonthEstimate, ApiError> {
    let params = minimum_wage::params().ok_or(ApiError::Internal)?;
    let net_params = MonthlyNetParams::resolve(params, data.first).map_err(|e| rules_error(&e))?;
    CombinedModel
        .estimate_month(&net_params, credit, &data.inputs)
        .map_err(|e| rules_error(&e))
}

/// The combined estimate and, with a main employer, the per-employer comparison.
fn estimate(
    data: &MonthData,
    credit: CreditPoints,
) -> Result<(MonthEstimate, Option<(MonthEstimate, PerEmployerSetup)>), ApiError> {
    let params = minimum_wage::params().ok_or(ApiError::Internal)?;
    let net_params = MonthlyNetParams::resolve(params, data.first).map_err(|e| rules_error(&e))?;
    let combined = combined(data, credit)?;
    let per_employer = match data.main {
        None => None,
        Some((main_id, deduct)) => {
            let secondary = SecondaryWithholding::MaxRate;
            let model = PerEmployerModel::resolve(params, data.first, main_id, secondary)
                .map_err(|e| rules_error(&e))?;
            let mut inputs = data.inputs.clone();
            if !inputs.iter().any(|w| w.workplace_id == main_id) {
                inputs.push(WorkplaceMonth {
                    workplace_id: main_id,
                    hours_gross: shift_rules::Agorot(0),
                    bonuses: shift_rules::Agorot(0),
                    travel_amount: shift_rules::Agorot(0),
                    work_days: 0,
                    deduct,
                });
                inputs.sort_by_key(|w| w.workplace_id);
            }
            let e = model
                .estimate_month(&net_params, credit, &inputs)
                .map_err(|e| rules_error(&e))?;
            Some((
                e,
                PerEmployerSetup {
                    main_workplace_id: main_id,
                    secondary,
                },
            ))
        }
    };
    Ok((combined, per_employer))
}

pub(crate) fn params_version() -> Result<String, ApiError> {
    Ok(minimum_wage::params()
        .ok_or(ApiError::Internal)?
        .meta
        .version
        .clone())
}

/// `GET /api/estimate?month=YYYY-MM`.
pub async fn month(
    State(state): State<AppState>,
    RawQuery(query): RawQuery,
) -> Result<Json<MonthResponse>, ApiError> {
    let first = query_param(query.as_deref(), "month")
        .and_then(parse_month)
        .filter(|d| d.year() >= FIRST_YEAR)
        .ok_or(ApiError::InvalidInput("invalid_query"))?;
    let data = month_data(&state, first).await?;
    let stored = credit_points(&state, first.year()).await?;
    let mut unverified = data.unverified.clone();
    let mut missing = Vec::new();
    let (combined, per_employer) = match stored {
        None => {
            missing.push(MISSING_CREDIT_POINTS);
            (None, None)
        }
        Some(h) => {
            let (c, p) = estimate(&data, points(h)?)?;
            merge(&mut unverified, &c.unverified_params);
            if let Some((p, _)) = &p {
                merge(&mut unverified, &p.unverified_params);
            }
            (Some(c), p)
        }
    };
    let (per_employer_estimate, per_employer_setup) = match per_employer {
        Some((e, s)) => (Some(e), Some(s)),
        None => (None, None),
    };
    Ok(Json(MonthResponse {
        month: format_month(first),
        tax_year: first.year(),
        credit_points_hundredths: stored,
        missing_inputs: missing,
        inputs: data.inputs,
        combined_estimate: combined,
        per_employer_estimate,
        per_employer_setup,
        params_version: params_version()?,
        unverified_params: unverified,
    }))
}

/// `GET /api/estimate/year?year=YYYY`: months of the combined estimate and the annual-liability
/// estimate. A year after the current one is `422 invalid_query`.
pub async fn year(
    State(state): State<AppState>,
    RawQuery(query): RawQuery,
) -> Result<Json<YearResponse>, ApiError> {
    let bad = || ApiError::InvalidInput("invalid_query");
    let today = workplaces::today(&state)?;
    let year = query_param(query.as_deref(), "year")
        .filter(|y| y.len() == 4)
        .and_then(|y| y.parse::<i16>().ok())
        .filter(|y| (FIRST_YEAR..=today.year()).contains(y))
        .ok_or_else(bad)?;
    let last_month: i8 = if year == today.year() {
        today.month()
    } else {
        12
    };
    let stored = credit_points(&state, year).await?;
    let mut unverified = Vec::new();
    let Some(h) = stored else {
        return Ok(Json(YearResponse {
            year,
            credit_points_hundredths: None,
            missing_inputs: vec![MISSING_CREDIT_POINTS],
            months: Vec::new(),
            annual_estimate: None,
            params_version: params_version()?,
            unverified_params: unverified,
        }));
    };
    let credit = points(h)?;
    let mut months = Vec::new();
    let mut records: Vec<MonthTaxRecord> = Vec::new();
    for m in 1..=last_month {
        let first = Date::new(year, m, 1).map_err(|_| bad())?;
        let data = month_data(&state, first).await?;
        merge(&mut unverified, &data.unverified);
        let (c, _) = estimate(&data, credit)?;
        merge(&mut unverified, &c.unverified_params);
        records.push(c.tax_record());
        months.push(YearMonth {
            month: format_month(first),
            gross: c.gross.0,
            taxable_income: c.taxable_income.0,
            income_tax: c.income_tax.0,
            national_insurance: c.national_insurance.0,
            health_tax: c.health_tax.0,
            total_deductions: c.total_deductions.0,
            net: c.net.0,
        });
    }
    let params = minimum_wage::params().ok_or(ApiError::Internal)?;
    let last = Date::new(year, last_month, 1).map_err(|_| bad())?;
    let annual_params =
        IncomeTaxParams::resolve(params, last, TaxPeriod::Annual).map_err(|e| rules_error(&e))?;
    let annual = shift_rules::estimate_annual_liability(&annual_params, credit, &records)
        .map_err(|e| rules_error(&e))?;
    merge(&mut unverified, &annual.unverified_params);
    Ok(Json(YearResponse {
        year,
        credit_points_hundredths: Some(h),
        missing_inputs: Vec::new(),
        months,
        annual_estimate: Some(annual),
        params_version: params_version()?,
        unverified_params: unverified,
    }))
}
