//! `shift-rules`: the Israeli rules engine of the shift tracker.
//!
//! Every figure this crate produces is an **estimate** (הערכה), never tax
//! advice.
//!
//! Invariants (CLAUDE.md, ADR-0004):
//! - Pure functions only: no file or network I/O, no system clock, no global
//!   mutable state. Parameters and instants are inputs.
//! - Money is integer agorot ([`Agorot`], `i64`); durations are integer
//!   minutes ([`Minutes`]); percentages are integer basis points
//!   ([`RateBp`]). Floating-point arithmetic is denied crate-wide.
//! - Every rate, threshold, ceiling and bracket comes from
//!   `params/<year>.json` (rule 3); none is hard-coded here.
#![deny(clippy::float_arithmetic)]
#![deny(clippy::float_cmp)]
#![deny(clippy::cast_precision_loss)]

pub mod annual;
pub mod clock;
pub mod combined;
pub mod deductions;
pub mod error;
pub mod gross;
pub mod leave;
pub mod money;
pub mod params;
pub mod tax;
pub mod worktime;

pub use annual::{
    AnnualLiabilityEstimate, AnnualOutcome, MonthTaxRecord, estimate_annual_liability,
};
pub use clock::{DayMinutes, month_range, shift_query_range, split_at_local_midnight};
pub use combined::{
    CombinedDetail, CombinedModel, EmployerWithholding, ModelChoice, ModelKind, MonthEstimate,
    MonthlyTaxModel, PerEmployerModel, SecondaryWithholding, TaxModel, WithholdingBasis,
    WorkplaceLines, WorkplaceMonth, split_by_share,
};
pub use deductions::{
    ContributionKind, ContributionLine, ContributionParams, ContributionsEstimate, DeductionFlags,
    MonthlyNetParams, NetEstimate, NetInput, TravelEstimate, TravelParams, TravelTaxTreatment,
    estimate_contribution, estimate_contributions, estimate_monthly_net, estimate_net,
    estimate_travel,
};
pub use error::{RulesError, ShiftProblem};
pub use gross::{
    CombinedTotals, PeriodTotals, TotalsRequest, WeekTotals, WorkdayReport, WorkplaceTotals,
    compute_totals, compute_workdays, minimum_hourly_wage, rate_on,
};
/// Civil date and weekday types used in the API (re-exported so callers
/// need no direct `jiff` dependency).
pub use jiff::civil::{Date, Weekday};
pub use leave::{
    AccrualBasis, EntitlementSource, LeaveBalances, LeaveDays, LeaveInput, LeaveKind, LeaveParams,
    LeaveTaken, LeaveWarning, OpeningBalance, SeniorityRow, SickBalance, SickOverride,
    VacationBalance, VacationEntitlement, VacationOverride, leave_balances, prorate_by_days_worked,
    recuperation_days, seniority_year, seniority_year_bounds, sick_month_accrual,
    statutory_work_days, vacation_entitlement,
};
pub use money::{Agorot, AmountError, Minutes, RateBp, Sign, parse_shekels};
pub use params::{
    Conflict, ConflictSource, ConflictStatus, LoadError, ParamEntry, ParamStatus, ParamsFile,
    ParamsMeta, Problem, SourceType, UnverifiedEntry, Violation, load_params, params_2026,
};
pub use tax::{
    CreditPoints, IncomeTaxEstimate, IncomeTaxParams, TaxBracket, TaxPeriod, estimate_income_tax,
    estimate_monthly_income_tax,
};
pub use worktime::{
    BASE_RATE_BP, Bucket, BucketKind, HolidayBlock, HoursParams, MAX_SHIFT_MINUTES, OvertimeTier,
    PayOverrides, RateChange, RestWindow, ScheduleType, ShiftInput, Warning, WeekTime, WeekType,
    Workday, WorkplaceRules,
};
