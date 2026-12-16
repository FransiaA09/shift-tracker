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

pub mod clock;
pub mod error;
pub mod gross;
pub mod money;
pub mod params;
pub mod worktime;

pub use clock::{DayMinutes, month_range, shift_query_range, split_at_local_midnight};
pub use error::{RulesError, ShiftProblem};
pub use gross::{
    CombinedTotals, PeriodTotals, TotalsRequest, WeekTotals, WorkdayReport, WorkplaceTotals,
    compute_totals, compute_workdays, minimum_hourly_wage, rate_on,
};
/// Civil date and weekday types used in the API (re-exported so callers
/// need no direct `jiff` dependency).
pub use jiff::civil::{Date, Weekday};
pub use money::{Agorot, AmountError, Minutes, RateBp, Sign, parse_shekels};
pub use params::{
    Conflict, ConflictSource, ConflictStatus, LoadError, ParamEntry, ParamStatus, ParamsFile,
    ParamsMeta, Problem, SourceType, UnverifiedEntry, Violation, load_params, params_2026,
};
pub use worktime::{
    BASE_RATE_BP, Bucket, BucketKind, HolidayBlock, HoursParams, MAX_SHIFT_MINUTES, OvertimeTier,
    PayOverrides, RateChange, RestWindow, ScheduleType, ShiftInput, Warning, WeekTime, WeekType,
    Workday, WorkplaceRules,
};
