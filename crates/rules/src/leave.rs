//! Leave ledger (T4.1): annual leave (vacation), sick leave and recuperation
//! days per workplace. Pure: no I/O, no clock; the "as of" date is an input.
//! Every figure is an **estimate** (הערכה).
//!
//! **Unit**: leave is integer hundredths of a work day ([`LeaveDays`]);
//! `150` is 1.5 days. No floats.
//!
//! Model (each step labelled per rule 4):
//!
//! 1. **Parameters** (Established, `params/<year>.json`, groups
//!    `annual_leave`, `sick_pay`, `recuperation_pay`), read once for the
//!    "as of" date (the last entry in force). Nothing is hard-coded here.
//! 2. **Seniority year** (Established, Annual Leave Law s.3: leave per work
//!    year with the employer): year `n` runs from the `(n-1)`th anniversary
//!    of the employment start to the day before the `n`th. A start on
//!    29 February has its anniversary on 28 February in common years
//!    (Inference: calendar clamping).
//! 3. **Vacation entitlement** for year `n`: a per-workplace contract value
//!    when one covers `n` (owner decision C6); otherwise the law's
//!    calendar-day table (s.3(a), Established) converted to work days:
//!    `net = gross − k × floor(gross / 7)`, `k` = 1 (six-day week) or 2
//!    (five-day week) rest days per seven leave days (Inference, param
//!    `gross_to_net_conversion`, `to_verify`; C9 resolved at T4.1 with the
//!    law-based default, 21 in year 13 of a five-day week).
//! 4. **Vacation accrual**:
//!    - `FullTime` (Inference: payroll practice; the law grants leave per
//!      work year): within the year, linearly by calendar days,
//!      `floor(E × days_elapsed / days_in_year)` hundredths; the full `E` on
//!      the year's last day.
//!    - `DaysWorked`, for hourly and part-time workers (Established, s.3(b):
//!      below 200 work days in a year the leave is proportional, fractions
//!      of a day are not counted): `floor_whole_days(E × min(w, 200) / 200)`
//!      with `w` the distinct work days of the year so far. Applying it to
//!      the running year is an Inference. The 240-day rule for a part year
//!      (s.3(c)) needs an employment end date, which is not modelled (TODO).
//!    - Fewer than 75 work days with the employer in total: flagged (law via
//!      Kol Zchut: no leave but a supplement of at least 4 % of wages).
//! 5. **Vacation balance** = opening + accrued − taken. It may go negative
//!    (leave in advance by agreement; flagged). Law s.7 allows carrying
//!    leave into the next two work years (param `carry_over`); there is no
//!    numeric cap, so the engine only flags a balance above the sum of the
//!    entitlements of the current and the two preceding years (Inference).
//! 6. **Sick accrual** (Established, Sick Pay Law via Kol Zchut): 1.5 days
//!    per full calendar month of employment, credited on the month's last
//!    day; a partial month (start mid-month) or a `DaysWorked` worker earns
//!    `days worked / divisor × 1.5` (divisor 21.66 five-day, 25 six-day),
//!    never more than a full month. The balance never rises above the cap
//!    (90 days; a contract may change both values); accrual beyond the cap
//!    is reported as `lost_to_cap`. Sick days taken beyond the balance are
//!    reported as `uncovered_taken` and the balance stays at zero.
//! 7. **Recuperation days** (Established, Kol Zchut): days for a completed
//!    seniority year from the params table; none before 12 months. The
//!    part-time proportion and the money value are not computed here (TODO).
//!
//! **Rounding** (engine decisions):
//! - full-time vacation accrual: floor to the hundredth, cumulative per
//!   seniority year (no drift: the year's total is exactly `E`);
//! - days-worked vacation: floor to whole days (law s.3: "a fraction of a
//!   leave day is not counted");
//! - partial-month sick accrual: half up to the hundredth, once per month
//!   (Kol Zchut example: 10 days / 21.66 × 1.5 = 0.6925 → 0.69).
//!
//! Events on the same date: leave taken is applied before the month-end
//! sick accrual (conservative).

use jiff::civil::Date;
use serde::Serialize;
use serde_json::Value;

use crate::error::RulesError;
use crate::money::{Agorot, Sign, parse_shekels};
use crate::params::ParamsFile;
use crate::worktime::{Resolver, WeekType};

/// Hundredths in one day.
const PER_DAY: i64 = 100;

/// A leave amount in integer hundredths of a work day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize)]
pub struct LeaveDays(pub i64);

impl LeaveDays {
    /// Whole days.
    #[must_use]
    pub const fn days(days: i64) -> Self {
        Self(days * PER_DAY)
    }
}

/// One row of a table keyed by seniority year.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SeniorityRow {
    pub years_from: u32,
    /// `None`: open-ended.
    pub years_to: Option<u32>,
    /// Whole days.
    pub days: i64,
}

/// The leave parameters in force on one date.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LeaveParams {
    /// Law s.3(a): calendar days per seniority year.
    pub annual_calendar_days: Vec<SeniorityRow>,
    /// Rest days removed per seven leave days, five-day week.
    pub rest_days_five_day: i64,
    /// Rest days removed per seven leave days, six-day week.
    pub rest_days_six_day: i64,
    /// Law s.3(b): below this many work days a year, leave is proportional.
    pub proration_min_work_days: i64,
    /// Law s.3(c), part year (read for display; not applied, see module doc).
    pub proration_min_work_days_part_year: i64,
    /// Below this many work days with the employer: no leave, a supplement.
    pub short_employment_min_work_days: i64,
    /// Law s.7: unused leave may be added to this many following years.
    pub carry_into_following_years: u32,
    pub sick_per_full_month: LeaveDays,
    pub sick_cap: LeaveDays,
    /// Partial-month divisor in hundredths of a day (21.66 → 2166).
    pub sick_divisor_five_day: i64,
    pub sick_divisor_six_day: i64,
    /// Recuperation days per completed seniority year.
    pub recuperation_days: Vec<SeniorityRow>,
    /// Private-sector value of one recuperation day.
    pub recuperation_day_value: Agorot,
    /// Parameter paths read whose entry is not `verified`.
    pub unverified: Vec<String>,
}

const ANNUAL: &str = "annual_leave";
const SICK: &str = "sick_pay";
const RECUP: &str = "recuperation_pay";
const CONVERSION_PATH: &str = "annual_leave.gross_to_net_conversion";

impl LeaveParams {
    /// Reads the leave parameters in force on `date`.
    ///
    /// # Errors
    ///
    /// [`RulesError::MissingParameter`] if an entry is not in force;
    /// [`RulesError::BadParameter`] for a wrong shape.
    pub fn resolve(params: &ParamsFile, date: Date) -> Result<Self, RulesError> {
        let mut r = Resolver {
            params,
            date: date.to_string(),
            unverified: Vec::new(),
        };
        let annual_calendar_days =
            table(r.value(ANNUAL, "statutory_days_gross_by_seniority", None)?)
                .ok_or_else(|| Resolver::bad(ANNUAL, "statutory_days_gross_by_seniority"))?;
        let rest = r.value(
            ANNUAL,
            "gross_to_net_conversion",
            Some("rest_days_per_seven_leave_days"),
        )?;
        let rest_day = |key: &str| {
            rest.get(key)
                .and_then(Value::as_i64)
                .filter(|v| (0..7).contains(v))
                .ok_or_else(|| Resolver::bad(ANNUAL, "gross_to_net_conversion"))
        };
        let rest_days_five_day = rest_day("five_day_week")?;
        let rest_days_six_day = rest_day("six_day_week")?;
        let proration_min_work_days = positive(
            r.int(ANNUAL, "proration", Some("full_year_min_work_days"))?,
            ANNUAL,
            "proration",
        )?;
        let proration_min_work_days_part_year = positive(
            r.int(ANNUAL, "proration", Some("partial_year_min_work_days"))?,
            ANNUAL,
            "proration",
        )?;
        let short_employment_min_work_days =
            r.int(ANNUAL, "short_employment_supplement", Some("min_work_days"))?;
        let carry = r.int(ANNUAL, "carry_over", Some("carry_into_following_years"))?;
        let carry_into_following_years =
            u32::try_from(carry).map_err(|_| Resolver::bad(ANNUAL, "carry_over"))?;

        let sick_per_full_month = hundredths(r.value(SICK, "accrual_days_per_full_month", None)?)
            .map(LeaveDays)
            .ok_or_else(|| Resolver::bad(SICK, "accrual_days_per_full_month"))?;
        let cap_days = r.int(SICK, "accrual_max_days", None)?;
        let sick_cap = LeaveDays(
            cap_days
                .checked_mul(PER_DAY)
                .ok_or_else(|| Resolver::bad(SICK, "accrual_max_days"))?,
        );
        let divisor = |r: &mut Resolver<'_>, key: &str| -> Result<i64, RulesError> {
            hundredths(r.value(SICK, "partial_month_accrual_divisor", Some(key))?)
                .filter(|v| *v > 0)
                .ok_or_else(|| Resolver::bad(SICK, "partial_month_accrual_divisor"))
        };
        let sick_divisor_five_day = divisor(&mut r, "five_day_week")?;
        let sick_divisor_six_day = divisor(&mut r, "six_day_week")?;

        let recuperation_days = table(r.value(RECUP, "days_by_seniority", None)?)
            .ok_or_else(|| Resolver::bad(RECUP, "days_by_seniority"))?;
        let recuperation_day_value = r
            .entry(RECUP, "day_value_private_sector")?
            .value_agorot()
            .map_err(|_| Resolver::bad(RECUP, "day_value_private_sector"))?;

        Ok(Self {
            annual_calendar_days,
            rest_days_five_day,
            rest_days_six_day,
            proration_min_work_days,
            proration_min_work_days_part_year,
            short_employment_min_work_days,
            carry_into_following_years,
            sick_per_full_month,
            sick_cap,
            sick_divisor_five_day,
            sick_divisor_six_day,
            recuperation_days,
            recuperation_day_value,
            unverified: r.unverified,
        })
    }

    const fn rest_days(&self, week_type: WeekType) -> i64 {
        match week_type {
            WeekType::FiveDay => self.rest_days_five_day,
            WeekType::SixDay => self.rest_days_six_day,
        }
    }

    const fn sick_divisor(&self, week_type: WeekType) -> i64 {
        match week_type {
            WeekType::FiveDay => self.sick_divisor_five_day,
            WeekType::SixDay => self.sick_divisor_six_day,
        }
    }
}

fn positive(v: i64, group: &str, name: &str) -> Result<i64, RulesError> {
    if v > 0 {
        Ok(v)
    } else {
        Err(Resolver::bad(group, name))
    }
}

/// A decimal string ("1.5", "21.66") or an integer as hundredths.
fn hundredths(value: &Value) -> Option<i64> {
    match value {
        Value::String(s) => parse_shekels(s, Sign::NonNegative).ok().map(|a| a.0),
        Value::Number(n) => n.as_i64().and_then(|v| v.checked_mul(PER_DAY)),
        _ => None,
    }
}

/// A seniority table: rows from year 1, contiguous, the last open-ended.
fn table(value: &Value) -> Option<Vec<SeniorityRow>> {
    let rows: Vec<SeniorityRow> = value
        .as_array()?
        .iter()
        .map(|row| {
            let from = u32::try_from(row.get("years_from")?.as_u64()?).ok()?;
            let to = match row.get("years_to")? {
                Value::Null => None,
                v => Some(u32::try_from(v.as_u64()?).ok()?),
            };
            let days = row.get("days")?.as_i64().filter(|d| *d >= 0)?;
            Some(SeniorityRow {
                years_from: from,
                years_to: to,
                days,
            })
        })
        .collect::<Option<_>>()?;
    table_valid(&rows).then_some(rows)
}

fn table_valid(rows: &[SeniorityRow]) -> bool {
    let mut next = 1;
    for (i, row) in rows.iter().enumerate() {
        if row.years_from != next {
            return false;
        }
        match row.years_to {
            Some(to) if to >= row.years_from && i + 1 < rows.len() => next = to + 1,
            None if i + 1 == rows.len() => return true,
            _ => return false,
        }
    }
    false
}

fn lookup(rows: &[SeniorityRow], year: u32) -> Option<i64> {
    rows.iter()
        .find(|r| r.years_from <= year && r.years_to.is_none_or(|to| year <= to))
        .map(|r| r.days)
}

// ---------------------------------------------------------------- inputs

/// How leave accrues at a workplace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AccrualBasis {
    /// Employed every day: accrual by elapsed time.
    FullTime,
    /// Hourly or part-time: accrual by the days actually worked.
    DaysWorked,
}

/// Leave type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LeaveKind {
    Vacation,
    Sick,
}

/// A contract value for vacation days (work days per seniority year) that
/// wins over the law-based default for the years it covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct VacationOverride {
    pub years_from: u32,
    /// `None`: open-ended.
    pub years_to: Option<u32>,
    pub days: LeaveDays,
}

/// Contract values for sick leave; `None` keeps the law's value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct SickOverride {
    pub per_full_month: Option<LeaveDays>,
    pub cap: Option<LeaveDays>,
}

/// Leave taken on one date.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct LeaveTaken {
    pub date: Date,
    pub kind: LeaveKind,
    /// Positive, for example `100` (a day) or `50` (half a day).
    pub amount: LeaveDays,
}

/// Balances known at the end of `date` (for example from a payslip).
/// Leave taken and accrued on or before `date` is inside them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct OpeningBalance {
    pub date: Date,
    pub vacation: LeaveDays,
    pub sick: LeaveDays,
}

/// Everything the ledger needs about one workplace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeaveInput {
    pub workplace_id: i64,
    /// First day of employment: seniority year 1 starts here.
    pub employment_start: Date,
    pub week_type: WeekType,
    pub basis: AccrualBasis,
    pub vacation_overrides: Vec<VacationOverride>,
    pub sick_override: SickOverride,
    /// `None`: zero balances on the day before `employment_start`.
    pub opening: Option<OpeningBalance>,
    /// Local dates with work (any order, duplicates allowed). Used by
    /// `DaysWorked` and by the partial first month of sick accrual.
    pub work_days: Vec<Date>,
    pub taken: Vec<LeaveTaken>,
}

// --------------------------------------------------------------- outputs

/// Where an entitlement came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EntitlementSource {
    /// The per-workplace contract value.
    Contract,
    /// The law's table converted per week type.
    Statutory,
}

/// Full-year vacation entitlement of one seniority year.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct VacationEntitlement {
    pub seniority_year: u32,
    /// The entitlement used: contract value or `statutory_work_days`.
    pub days: LeaveDays,
    pub source: EntitlementSource,
    /// Law s.3(a), calendar days.
    pub statutory_calendar_days: i64,
    /// Calendar days converted to work days for the week type.
    pub statutory_work_days: LeaveDays,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct VacationBalance {
    pub opening: LeaveDays,
    pub accrued: LeaveDays,
    pub taken: LeaveDays,
    /// `opening + accrued − taken`; may be negative.
    pub balance: LeaveDays,
    /// Entitlement of the seniority year containing the "as of" date.
    pub entitlement: VacationEntitlement,
    /// Sum of the full entitlements of the current year and the two
    /// preceding ones (law s.7 window; Inference).
    pub carry_window: LeaveDays,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SickBalance {
    pub opening: LeaveDays,
    /// Accrual actually credited (after the cap).
    pub accrued: LeaveDays,
    /// Accrual not credited because the balance was at the cap.
    pub lost_to_cap: LeaveDays,
    /// Days taken and covered by the balance.
    pub taken: LeaveDays,
    /// Days taken beyond the balance.
    pub uncovered_taken: LeaveDays,
    pub balance: LeaveDays,
    pub per_full_month: LeaveDays,
    pub cap: LeaveDays,
}

/// Something the user should look at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LeaveWarning {
    /// Vacation balance below zero (leave in advance).
    VacationBalanceNegative,
    /// Vacation balance above the law s.7 carry window.
    VacationAboveCarryWindow,
    /// `DaysWorked` with fewer than the minimum days with the employer:
    /// by law no leave, but a wage supplement instead.
    ShortEmployment,
    /// Sick days were taken beyond the balance.
    SickTakenBeyondBalance,
}

/// The ledger of one workplace on one date.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LeaveBalances {
    pub workplace_id: i64,
    pub as_of: Date,
    pub seniority_year: u32,
    pub vacation: VacationBalance,
    pub sick: SickBalance,
    /// Recuperation days for the last completed seniority year; `None`
    /// before 12 months.
    pub recuperation_days: Option<i64>,
    pub warnings: Vec<LeaveWarning>,
    /// Parameter paths used whose entry is not `verified`.
    pub unverified: Vec<String>,
}

// ------------------------------------------------------------- seniority

fn anniversary(start: Date, years: u32) -> Result<Date, RulesError> {
    let span = jiff::Span::new()
        .try_years(i64::from(years))
        .map_err(|_| RulesError::OutOfRange)?;
    start.checked_add(span).map_err(|_| RulesError::OutOfRange)
}

fn day_before(date: Date) -> Result<Date, RulesError> {
    date.yesterday().map_err(|_| RulesError::OutOfRange)
}

/// Days from `a` to `b` (`b − a`).
fn days_between(a: Date, b: Date) -> Result<i64, RulesError> {
    b.since((jiff::Unit::Day, a))
        .map(|s| i64::from(s.get_days()))
        .map_err(|_| RulesError::OutOfRange)
}

/// The seniority year (1-based) that contains `date`.
///
/// # Errors
///
/// [`RulesError::InvalidPeriod`] if `date` is before `employment_start`.
pub fn seniority_year(employment_start: Date, date: Date) -> Result<u32, RulesError> {
    if date < employment_start {
        return Err(RulesError::InvalidPeriod);
    }
    let diff = u32::try_from(i32::from(date.year()) - i32::from(employment_start.year()))
        .map_err(|_| RulesError::OutOfRange)?;
    let completed = if anniversary(employment_start, diff)? > date {
        diff.saturating_sub(1)
    } else {
        diff
    };
    Ok(completed + 1)
}

/// First and last day of seniority year `year` (1-based).
///
/// # Errors
///
/// [`RulesError::OutOfRange`] for year 0 or a date out of range.
pub fn seniority_year_bounds(
    employment_start: Date,
    year: u32,
) -> Result<(Date, Date), RulesError> {
    if year == 0 {
        return Err(RulesError::OutOfRange);
    }
    let first = anniversary(employment_start, year - 1)?;
    let last = day_before(anniversary(employment_start, year)?)?;
    Ok((first, last))
}

// ----------------------------------------------------------- entitlement

/// The law's calendar days for `year`, converted to work days.
///
/// # Errors
///
/// [`RulesError::OutOfRange`] for year 0.
pub fn statutory_work_days(
    params: &LeaveParams,
    week_type: WeekType,
    year: u32,
) -> Result<(i64, LeaveDays), RulesError> {
    let gross = lookup(&params.annual_calendar_days, year).ok_or(RulesError::OutOfRange)?;
    let net = gross - params.rest_days(week_type) * (gross / 7);
    Ok((gross, LeaveDays::days(net)))
}

/// Full-year vacation entitlement of `year`: the contract override that
/// covers it (the first in the list wins), else the statutory value.
///
/// # Errors
///
/// [`RulesError::OutOfRange`] for year 0.
pub fn vacation_entitlement(
    params: &LeaveParams,
    week_type: WeekType,
    overrides: &[VacationOverride],
    year: u32,
) -> Result<VacationEntitlement, RulesError> {
    let (statutory_calendar_days, statutory_work_days) =
        statutory_work_days(params, week_type, year)?;
    let contract = overrides
        .iter()
        .find(|o| o.years_from <= year && o.years_to.is_none_or(|to| year <= to));
    let (days, source) = match contract {
        Some(o) => (o.days, EntitlementSource::Contract),
        None => (statutory_work_days, EntitlementSource::Statutory),
    };
    Ok(VacationEntitlement {
        seniority_year: year,
        days,
        source,
        statutory_calendar_days,
        statutory_work_days,
    })
}

/// Law s.3(b): below `min_days` work days the leave is
/// `full × days / min_days`, fractions of a day dropped.
#[must_use]
pub fn prorate_by_days_worked(full: LeaveDays, days_worked: i64, min_days: i64) -> LeaveDays {
    if min_days <= 0 || days_worked >= min_days {
        return full;
    }
    let exact = i128::from(full.0) * i128::from(days_worked.max(0)) / i128::from(min_days);
    let whole = exact / i128::from(PER_DAY) * i128::from(PER_DAY);
    // `whole <= full.0`, so it fits in i64.
    LeaveDays(i64::try_from(whole).unwrap_or(full.0))
}

/// Recuperation days for `completed_years` of seniority; `None` before the
/// first full year.
#[must_use]
pub fn recuperation_days(params: &LeaveParams, completed_years: u32) -> Option<i64> {
    if completed_years == 0 {
        return None;
    }
    lookup(&params.recuperation_days, completed_years)
}

/// Sick accrual of one month: a full month, or `days_worked / divisor ×
/// per_full_month` (half up, at most a full month).
#[must_use]
pub fn sick_month_accrual(
    per_full_month: LeaveDays,
    divisor_hundredths: i64,
    full_month: bool,
    days_worked: i64,
) -> LeaveDays {
    if full_month || divisor_hundredths <= 0 {
        return per_full_month;
    }
    let num = i128::from(days_worked.max(0)) * i128::from(per_full_month.0) * i128::from(PER_DAY);
    let den = i128::from(divisor_hundredths);
    let rounded = (2 * num + den) / (2 * den);
    LeaveDays(i64::try_from(rounded).map_or(per_full_month.0, |r| r.min(per_full_month.0)))
}

// ---------------------------------------------------------------- ledger

struct Ledger<'a> {
    params: &'a LeaveParams,
    input: &'a LeaveInput,
    /// Sorted, distinct.
    work_days: Vec<Date>,
    used_statutory: bool,
}

impl Ledger<'_> {
    fn worked_in(&self, first: Date, last: Date) -> i64 {
        let lo = self.work_days.partition_point(|d| *d < first);
        let hi = self.work_days.partition_point(|d| *d <= last);
        i64::try_from(hi.saturating_sub(lo)).unwrap_or(i64::MAX)
    }

    fn entitlement(&mut self, year: u32) -> Result<VacationEntitlement, RulesError> {
        let e = vacation_entitlement(
            self.params,
            self.input.week_type,
            &self.input.vacation_overrides,
            year,
        )?;
        if e.source == EntitlementSource::Statutory {
            self.used_statutory = true;
        }
        Ok(e)
    }

    /// Vacation accrued from the employment start through `date` inclusive.
    fn vacation_cumulative(&mut self, date: Date) -> Result<LeaveDays, RulesError> {
        let start = self.input.employment_start;
        if date < start {
            return Ok(LeaveDays(0));
        }
        let current = seniority_year(start, date)?;
        let mut total: i64 = 0;
        for year in 1..=current {
            let full = self.entitlement(year)?.days;
            let (first, last) = seniority_year_bounds(start, year)?;
            let until = if year == current { date } else { last };
            let part = match self.input.basis {
                AccrualBasis::FullTime => {
                    let elapsed = days_between(first, until)? + 1;
                    let length = days_between(first, last)? + 1;
                    let exact = i128::from(full.0) * i128::from(elapsed) / i128::from(length);
                    i64::try_from(exact).map_err(|_| RulesError::OutOfRange)?
                }
                AccrualBasis::DaysWorked => {
                    prorate_by_days_worked(
                        full,
                        self.worked_in(first, until),
                        self.params.proration_min_work_days,
                    )
                    .0
                }
            };
            total = total.checked_add(part).ok_or(RulesError::OutOfRange)?;
        }
        Ok(LeaveDays(total))
    }
}

fn invalid(workplace_id: i64, reason: &'static str) -> RulesError {
    RulesError::InvalidWorkplace {
        workplace_id,
        reason,
    }
}

fn validate(input: &LeaveInput) -> Result<(), RulesError> {
    let id = input.workplace_id;
    for o in &input.vacation_overrides {
        if o.years_from == 0 || o.years_to.is_some_and(|to| to < o.years_from) || o.days.0 < 0 {
            return Err(invalid(id, "invalid vacation override"));
        }
    }
    let sick = input.sick_override;
    if sick.per_full_month.is_some_and(|d| d.0 < 0) || sick.cap.is_some_and(|d| d.0 < 0) {
        return Err(invalid(id, "invalid sick override"));
    }
    if let Some(o) = input.opening
        && o.date < day_before(input.employment_start)?
    {
        return Err(invalid(id, "opening balance before employment start"));
    }
    if input.taken.iter().any(|t| t.amount.0 <= 0) {
        return Err(invalid(id, "leave taken must be positive"));
    }
    if input.taken.iter().any(|t| t.date < input.employment_start) {
        return Err(invalid(id, "leave taken before employment start"));
    }
    if input.work_days.iter().any(|d| *d < input.employment_start) {
        return Err(invalid(id, "work day before employment start"));
    }
    Ok(())
}

/// Sick balance: events in date order, leave taken before the same day's
/// month-end accrual.
fn sick_ledger(
    ledger: &Ledger<'_>,
    opening: OpeningBalance,
    as_of: Date,
) -> Result<SickBalance, RulesError> {
    let (params, input) = (ledger.params, ledger.input);
    let start = input.employment_start;
    let in_window = |d: Date| opening.date < d && d <= as_of;
    let per_full_month = input
        .sick_override
        .per_full_month
        .unwrap_or(params.sick_per_full_month);
    let cap = input.sick_override.cap.unwrap_or(params.sick_cap);
    let divisor = params.sick_divisor(input.week_type);
    let mut events: Vec<(Date, u8, i64)> = input
        .taken
        .iter()
        .filter(|t| t.kind == LeaveKind::Sick && in_window(t.date))
        .map(|t| (t.date, 0, t.amount.0))
        .collect();
    let mut month = start.max(opening.date).first_of_month();
    loop {
        let last = month.last_of_month();
        if last > as_of {
            break;
        }
        if last >= start && in_window(last) {
            let full = input.basis == AccrualBasis::FullTime && start <= month;
            let worked = ledger.worked_in(month, last);
            let amount = sick_month_accrual(per_full_month, divisor, full, worked);
            events.push((last, 1, amount.0));
        }
        month = last.tomorrow().map_err(|_| RulesError::OutOfRange)?;
    }
    events.sort_by_key(|(d, order, _)| (*d, *order));
    let mut sick = SickBalance {
        opening: opening.sick,
        accrued: LeaveDays(0),
        lost_to_cap: LeaveDays(0),
        taken: LeaveDays(0),
        uncovered_taken: LeaveDays(0),
        balance: opening.sick,
        per_full_month,
        cap,
    };
    for (_, order, amount) in events {
        let balance = sick.balance.0;
        if order == 0 {
            let covered = amount.min(balance.max(0));
            sick.balance.0 -= covered;
            sick.taken.0 += covered;
            sick.uncovered_taken.0 += amount - covered;
        } else {
            // An opening balance already above the cap is not cut.
            let credited = (balance + amount).min(cap.0.max(balance)) - balance;
            sick.balance.0 += credited;
            sick.accrued.0 += credited;
            sick.lost_to_cap.0 += amount - credited;
        }
    }
    Ok(sick)
}

/// Vacation and sick balances of one workplace at the end of `as_of`.
///
/// # Errors
///
/// [`RulesError::InvalidPeriod`] if `as_of` is before the employment start
/// or the opening date; [`RulesError::InvalidWorkplace`] for inconsistent
/// input; [`RulesError::OutOfRange`] on overflow.
pub fn leave_balances(
    params: &LeaveParams,
    input: &LeaveInput,
    as_of: Date,
) -> Result<LeaveBalances, RulesError> {
    validate(input)?;
    let start = input.employment_start;
    let opening = input.opening.unwrap_or(OpeningBalance {
        date: day_before(start)?,
        vacation: LeaveDays(0),
        sick: LeaveDays(0),
    });
    if as_of < start || as_of < opening.date {
        return Err(RulesError::InvalidPeriod);
    }
    let mut work_days = input.work_days.clone();
    work_days.sort_unstable();
    work_days.dedup();
    let mut ledger = Ledger {
        params,
        input,
        work_days,
        used_statutory: false,
    };

    let in_window = |d: Date| opening.date < d && d <= as_of;
    let mut warnings = Vec::new();

    // Vacation.
    let accrued = LeaveDays(
        ledger.vacation_cumulative(as_of)?.0 - ledger.vacation_cumulative(opening.date)?.0,
    );
    let vacation_taken: i64 = input
        .taken
        .iter()
        .filter(|t| t.kind == LeaveKind::Vacation && in_window(t.date))
        .try_fold(0_i64, |acc, t| acc.checked_add(t.amount.0))
        .ok_or(RulesError::OutOfRange)?;
    let vacation_balance = opening
        .vacation
        .0
        .checked_add(accrued.0)
        .and_then(|v| v.checked_sub(vacation_taken))
        .ok_or(RulesError::OutOfRange)?;
    let current_year = seniority_year(start, as_of)?;
    let entitlement = ledger.entitlement(current_year)?;
    let mut carry_window = 0_i64;
    let window_first = current_year
        .saturating_sub(params.carry_into_following_years)
        .max(1);
    for year in window_first..=current_year {
        carry_window += ledger.entitlement(year)?.days.0;
    }
    if vacation_balance < 0 {
        warnings.push(LeaveWarning::VacationBalanceNegative);
    }
    if vacation_balance > carry_window {
        warnings.push(LeaveWarning::VacationAboveCarryWindow);
    }
    if input.basis == AccrualBasis::DaysWorked
        && ledger.worked_in(start, as_of) < params.short_employment_min_work_days
    {
        warnings.push(LeaveWarning::ShortEmployment);
    }

    let sick = sick_ledger(&ledger, opening, as_of)?;
    if sick.uncovered_taken.0 > 0 {
        warnings.push(LeaveWarning::SickTakenBeyondBalance);
    }

    let mut unverified: Vec<String> = params
        .unverified
        .iter()
        .filter(|p| p.as_str() != CONVERSION_PATH || ledger.used_statutory)
        .cloned()
        .collect();
    unverified.sort();

    Ok(LeaveBalances {
        workplace_id: input.workplace_id,
        as_of,
        seniority_year: current_year,
        vacation: VacationBalance {
            opening: opening.vacation,
            accrued,
            taken: LeaveDays(vacation_taken),
            balance: LeaveDays(vacation_balance),
            entitlement,
            carry_window: LeaveDays(carry_window),
        },
        sick,
        recuperation_days: recuperation_days(params, current_year - 1),
        warnings,
        unverified,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_shape_is_checked() {
        let row = |f, t, d| SeniorityRow {
            years_from: f,
            years_to: t,
            days: d,
        };
        assert!(table_valid(&[row(1, Some(5), 16), row(6, None, 18)]));
        assert!(!table_valid(&[row(2, None, 16)]));
        assert!(!table_valid(&[row(1, Some(5), 16), row(7, None, 18)]));
        assert!(!table_valid(&[row(1, Some(5), 16)]));
        assert!(!table_valid(&[row(1, None, 16), row(2, None, 16)]));
        assert!(!table_valid(&[]));
    }

    #[test]
    fn hundredths_parse() {
        assert_eq!(hundredths(&Value::from("1.5")), Some(150));
        assert_eq!(hundredths(&Value::from("21.66")), Some(2166));
        assert_eq!(hundredths(&Value::from(90)), Some(9000));
        assert_eq!(hundredths(&Value::Null), None);
    }
}
