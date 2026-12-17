//! Hours engine (T2.2): splits worked minutes into regular, overtime and
//! rest-day buckets, per workplace and work day. Pure: no I/O, no clock.
//!
//! Model (each step is an engine decision, labelled per rule 4):
//!
//! 1. **Minutes.** Instants are unix seconds (UTC), floored to whole UTC
//!    minutes. Worked minutes = floored end - floored start - break.
//! 2. **Break** (Inference: simplest deterministic rule): the unpaid break is
//!    removed from the *end* of the shift, so it never counts as night or
//!    rest-window time it might not have been.
//! 3. **Work day** (Inference: common payroll practice): a shift belongs to
//!    the local (Asia/Jerusalem) date on which it *starts*; a shift that
//!    crosses midnight stays one work day. Shifts of one workplace that start
//!    on the same local date form one work day.
//! 4. **Night work day** (Established: law s.1, `night_work_definition`): at
//!    least `min_minutes_in_window` worked minutes inside the local night
//!    window. Its day standard is at most `night_shift_full_day_minutes`
//!    (law s.2(b)), and its overtime is counted per day only
//!    (`night_shift_overtime_counted_per_day_only`, Kol Zchut): weekly excess
//!    is never moved onto a night day. Its regular minutes still count
//!    towards the week (Inference: they are hours worked in that week).
//! 5. **Day standard** (Established, params): five-day week: the regular day,
//!    or the short day on the workplace's chosen short weekday (if none is
//!    chosen, every day uses the regular day and the weekly standard absorbs
//!    the difference over a full week); six-day week: the regular day, or the
//!    shorter day on the day before the weekly rest day. Workplace overrides
//!    (D12) replace the regular and before-rest values.
//! 6. **Weekly standard** (Established, Kol Zchut example "a Friday after a
//!    42-hour Sun–Thu week gives 2 h at 125 % and 2 h at 150 %"): the week
//!    starts on the day after the rest day. A non-night day's regular quota
//!    is `min(day standard, weekly standard - regular minutes earlier in the
//!    week)`, so daily and weekly excess are never counted twice.
//! 7. **Tiers** (Established: law s.16(a)): a day's overtime minutes (daily
//!    and weekly excess together) are its *last* minutes, chronologically;
//!    the tier of an overtime minute depends on its index among the day's
//!    overtime minutes.
//! 8. **Weekly rest** (Established: law s.17(a)(1), at least 150 %): minutes
//!    inside the workplace's rest window are paid at `max(tier rate, rest
//!    rate)`. Overtime during the rest (often cited 175 % / 200 %) is
//!    `to_verify` in params, so such minutes use the max rule and the result
//!    is flagged (Inference: a lower bound). Without a configured window the
//!    rest window is the whole local rest day, 00:00–24:00 (Inference; the
//!    law's rest starts on Friday evening for most workers, so configure the
//!    window per workplace for accuracy).
//!    A workplace contract may instead give `rest_overtime_tiers` (for
//!    example 175 % for the first 2 overtime hours, 200 % after), and
//!    `weekly_counts_all_hours` (every worked minute counts towards the
//!    weekly standard; past it, every minute is overtime, tiers restarting
//!    each work day). See `tests/golden/hours/` cases `contract_*`.
//!    **Holidays** (owner, D16): each holiday block is rest like the weekly
//!    rest, from the rest window's start time on the eve to its end time on
//!    the day after the block; overlapping the weekly rest changes nothing.
//!    Which days form a block is decided by the caller (the API's table).
//! 9. **Night premium**: none by law (params note); a workplace may add one
//!    in basis points on top of every night-window minute's rate.

use std::collections::{BTreeMap, BTreeSet};

use jiff::civil::{Date, Weekday};
use jiff::tz::TimeZone;
use serde::Serialize;
use serde_json::Value;

use crate::clock::{
    MINUTES_PER_DAY, MINUTES_PER_WEEK, add_days, date_of_local_minute, local_minute,
    local_minute_at, sunday_zero, time_zone, weekday_of_local_minute,
};
use crate::error::{RulesError, ShiftProblem};
use crate::money::{Agorot, Minutes, RateBp};
use crate::params::{ParamEntry, ParamStatus, ParamsFile};

/// 100 %: the identity multiplier of an ordinary minute. Not a legal rate;
/// every premium and tier rate comes from the parameter file or the workplace.
pub const BASE_RATE_BP: RateBp = RateBp(10_000);

/// Sanity bound on one shift (seven days). Not a labour rule: it only stops
/// a mistyped end date from producing a year-long shift.
pub const MAX_SHIFT_MINUTES: i64 = MINUTES_PER_WEEK;

/// Path of the parameter that would price overtime during the weekly rest.
const REST_OVERTIME_PARAM: &str = "hours_of_work.weekly_rest_overtime_rates";

/// D7: the workplace's schedule type (column `workplace.schedule_type`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleType {
    /// 24/7 with night shifts; five- or six-day week.
    ShiftBased,
    /// Day shifts, five-day week.
    DayFiveDay,
}

/// Five- or six-day work week (column `workplace.week_days`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WeekType {
    FiveDay,
    SixDay,
}

/// A local weekday and minute of day, for example Friday 16:00.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeekTime {
    pub weekday: Weekday,
    /// 0..=1439.
    pub minute_of_day: i64,
}

/// The weekly rest window, in local time, `[start, end)`; it may wrap
/// around the end of the week.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestWindow {
    pub start: WeekTime,
    pub end: WeekTime,
}

/// A run of consecutive holiday rest days (local dates, inclusive), for
/// example Rosh Hashana = two days. Paid like the weekly rest (step 8b).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HolidayBlock {
    pub first: Date,
    pub last: Date,
}

/// One overtime tier: from the `after_overtime_minutes`-th overtime minute
/// of a day on, minutes are paid at `rate_bp`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct OvertimeTier {
    pub after_overtime_minutes: i64,
    pub rate_bp: RateBp,
}

/// Per-workplace overrides (table `pay_rule` and the workplace's daily
/// standard columns). `None` means "use the parameter file".
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PayOverrides {
    /// Regular day standard (five- or six-day week).
    pub daily_standard_minutes: Option<i64>,
    /// Six-day week: the day before the weekly rest.
    pub daily_standard_before_rest_minutes: Option<i64>,
    /// Weekly standard.
    pub weekly_standard_minutes: Option<i64>,
    /// Overtime tiers; the first must start at 0, starts strictly increase.
    pub overtime_tiers: Option<Vec<OvertimeTier>>,
    /// Rate for minutes in the weekly rest window.
    pub rest_day_rate_bp: Option<RateBp>,
    /// Added to the rate of every minute in the night window (no premium
    /// when `None`: the law grants none).
    pub night_premium_bp: Option<RateBp>,
    /// Contract: overtime tiers inside the weekly rest window (for example
    /// 175 % then 200 %), indexed like `overtime_tiers` by the day's overtime
    /// minute. `None`: `max(tier rate, rest rate)`, flagged as unverified.
    pub rest_overtime_tiers: Option<Vec<OvertimeTier>>,
    /// Contract: every worked minute of the week (overtime included) counts
    /// towards the weekly standard, and once it is reached every further
    /// minute is overtime, night days included. `false`: the law's model
    /// (only regular minutes count; step 6 of the module docs).
    pub weekly_counts_all_hours: bool,
    /// Contract: regular minutes of a night work day before overtime starts
    /// (step 4). `None`: the law, `min(day standard, night_shift_full_day_minutes)`.
    pub night_day_standard_minutes: Option<i64>,
}

/// An hourly rate in force from a local date (table `rate_history`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateChange {
    pub effective_from: Date,
    pub hourly_rate: Agorot,
}

/// Everything the engine needs to know about one workplace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkplaceRules {
    pub id: i64,
    pub schedule_type: ScheduleType,
    pub week_type: WeekType,
    /// The weekly rest day. [`WorkplaceRules::new`] sets Saturday (law s.9:
    /// for a Jewish worker the rest includes the Sabbath).
    pub rest_day: Weekday,
    /// `None`: the whole local rest day.
    pub rest_window: Option<RestWindow>,
    /// Five-day week: the fixed shortened day, if the contract names one.
    pub five_day_short_day: Option<Weekday>,
    pub overrides: PayOverrides,
    /// Rate history, any order; the latest `effective_from <= day` applies.
    pub rates: Vec<RateChange>,
    /// Holiday rest days (step 8b). Empty: no holiday premium.
    pub holidays: Vec<HolidayBlock>,
}

impl WorkplaceRules {
    /// A workplace with Saturday rest, no rest window, no short day, no
    /// overrides and no rates.
    #[must_use]
    pub fn new(id: i64, schedule_type: ScheduleType, week_type: WeekType) -> Self {
        Self {
            id,
            schedule_type,
            week_type,
            rest_day: Weekday::Saturday,
            rest_window: None,
            five_day_short_day: None,
            overrides: PayOverrides::default(),
            rates: Vec::new(),
            holidays: Vec::new(),
        }
    }

    fn validate(&self) -> Result<(), RulesError> {
        let bad = |reason| RulesError::InvalidWorkplace {
            workplace_id: self.id,
            reason,
        };
        if self.schedule_type == ScheduleType::DayFiveDay && self.week_type != WeekType::FiveDay {
            return Err(bad("day_five_day requires a five-day week"));
        }
        if let Some(w) = self.rest_window {
            let range = 0..MINUTES_PER_DAY;
            if !range.contains(&w.start.minute_of_day) || !range.contains(&w.end.minute_of_day) {
                return Err(bad("rest window minute_of_day must be 0..=1439"));
            }
            if week_minute(w.start) == week_minute(w.end) {
                return Err(bad("rest window start equals its end"));
            }
        }
        let o = &self.overrides;
        for value in [
            o.daily_standard_minutes,
            o.daily_standard_before_rest_minutes,
            o.weekly_standard_minutes,
            o.night_day_standard_minutes,
        ]
        .into_iter()
        .flatten()
        {
            if !(0..=MINUTES_PER_WEEK).contains(&value) {
                return Err(bad("standard minutes out of range"));
            }
        }
        for tiers in [&o.overtime_tiers, &o.rest_overtime_tiers]
            .into_iter()
            .flatten()
        {
            validate_tiers(tiers)
                .map_err(|()| bad("overtime tiers must start at 0 and increase"))?;
        }
        if self.rates.iter().any(|r| r.hourly_rate.0 < 0) {
            return Err(bad("negative hourly rate"));
        }
        Ok(())
    }

    fn in_rest(&self, local: i64) -> bool {
        let weekday = weekday_of_local_minute(local);
        match self.rest_window {
            None => weekday == sunday_zero(self.rest_day),
            Some(w) => {
                let x = weekday * MINUTES_PER_DAY + local.rem_euclid(MINUTES_PER_DAY);
                let (s, e) = (week_minute(w.start), week_minute(w.end));
                if s < e {
                    (s..e).contains(&x)
                } else {
                    x >= s || x < e
                }
            }
        }
    }
}

impl WorkplaceRules {
    /// Local-minute ranges `[start, end)` paid as rest because of a holiday
    /// (step 8b): with a rest window, from its start time on the eve to its
    /// end time on the day after the block (Friday 16:00 -> Sunday 04:00
    /// becomes eve 16:00 -> day after 04:00); without one, the block's own
    /// calendar days. Overlaps with the weekly rest are simply the same rest
    /// (no double premium).
    fn holiday_ranges(&self) -> Result<Vec<(i64, i64)>, RulesError> {
        self.holidays
            .iter()
            .map(|b| {
                let (start, end) = match self.rest_window {
                    Some(w) => (
                        local_minute_at(add_days(b.first, -1)?, w.start.minute_of_day)?,
                        local_minute_at(add_days(b.last, 1)?, w.end.minute_of_day)?,
                    ),
                    None => (
                        local_minute_at(b.first, 0)?,
                        local_minute_at(add_days(b.last, 1)?, 0)?,
                    ),
                };
                Ok((start, end))
            })
            .collect()
    }
}

fn week_minute(t: WeekTime) -> i64 {
    sunday_zero(t.weekday) * MINUTES_PER_DAY + t.minute_of_day
}

fn validate_tiers(tiers: &[OvertimeTier]) -> Result<(), ()> {
    match tiers.first() {
        Some(t) if t.after_overtime_minutes == 0 => {}
        _ => return Err(()),
    }
    if tiers
        .windows(2)
        .all(|w| w[0].after_overtime_minutes < w[1].after_overtime_minutes)
    {
        Ok(())
    } else {
        Err(())
    }
}

/// One shift as stored (table `shift`); only closed shifts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShiftInput {
    pub workplace_id: i64,
    /// Unix seconds, UTC.
    pub start_utc: i64,
    /// Unix seconds, UTC; after `start_utc`.
    pub end_utc: i64,
    /// Unpaid break, whole minutes.
    pub break_minutes: i64,
    /// Per-shift pay adjustment, basis points (0 = none, >= -10 000).
    pub pay_adjustment_bp: i32,
}

/// The hours parameters in force on one date, read from the parameter file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HoursParams {
    pub weekly_standard_minutes: i64,
    pub five_day_regular_minutes: i64,
    pub five_day_short_minutes: i64,
    pub six_day_regular_minutes: i64,
    pub six_day_before_rest_minutes: i64,
    /// Local minute of day the night window starts (22:00 = 1320).
    pub night_window_start: i64,
    /// Local minute of day the night window ends (06:00 = 360).
    pub night_window_end: i64,
    pub night_min_minutes_in_window: i64,
    pub night_day_minutes: i64,
    pub overtime_tiers: Vec<OvertimeTier>,
    pub rest_rate_bp: RateBp,
    /// Legal limits, used for warnings only.
    pub max_day_minutes: i64,
    pub max_week_overtime_minutes: i64,
    /// Parameter paths read whose entry is not `verified`.
    pub unverified: Vec<String>,
}

impl HoursParams {
    /// Reads every hours parameter in force on `date`.
    ///
    /// # Errors
    ///
    /// [`RulesError::MissingParameter`] or [`RulesError::BadParameter`].
    pub fn resolve(params: &ParamsFile, date: Date) -> Result<Self, RulesError> {
        const G: &str = "hours_of_work";
        let mut r = Resolver {
            params,
            date: date.to_string(),
            unverified: Vec::new(),
        };
        let five = "five_day_week_day_standard";
        let six = "six_day_week_default_day_standard";
        let night = "night_work_definition";
        let limits = "overtime_limits";
        let tier1 = "overtime_tier1";
        let tier1_minutes = r.int(G, tier1, Some("max_minutes_per_day"))?;
        let overtime_tiers = vec![
            OvertimeTier {
                after_overtime_minutes: 0,
                rate_bp: r.bp(G, tier1, Some("rate_bp"))?,
            },
            OvertimeTier {
                after_overtime_minutes: tier1_minutes,
                rate_bp: r.bp(G, "overtime_tier2_rate_bp", None)?,
            },
        ];
        if validate_tiers(&overtime_tiers).is_err() {
            return Err(Resolver::bad(G, tier1));
        }
        Ok(Self {
            weekly_standard_minutes: r.int(G, "weekly_hours_private_sector", None)?,
            five_day_regular_minutes: r.int(G, five, Some("regular_day_minutes"))?,
            five_day_short_minutes: r.int(G, five, Some("short_day_minutes"))?,
            six_day_regular_minutes: r.int(G, six, Some("regular_day_minutes"))?,
            six_day_before_rest_minutes: r.int(G, six, Some("day_before_weekly_rest_minutes"))?,
            night_window_start: r.clock_time(G, night, "window_start")?,
            night_window_end: r.clock_time(G, night, "window_end")?,
            night_min_minutes_in_window: r.int(G, night, Some("min_minutes_in_window"))?,
            night_day_minutes: r.int(G, "night_shift_full_day_minutes", None)?,
            overtime_tiers,
            rest_rate_bp: r.bp(G, "weekly_rest_work_rate_bp", None)?,
            max_day_minutes: r.int(G, limits, Some("max_day_minutes_including_overtime"))?,
            max_week_overtime_minutes: r.int(G, limits, Some("max_overtime_minutes_per_week"))?,
            unverified: r.unverified,
        })
    }

    fn in_night(&self, local: i64) -> bool {
        let m = local.rem_euclid(MINUTES_PER_DAY);
        let (s, e) = (self.night_window_start, self.night_window_end);
        if s < e {
            (s..e).contains(&m)
        } else {
            m >= s || m < e
        }
    }
}

/// Reads parameter entries in force on one date and records the paths
/// whose entry is not `verified`. Shared by the hours and tax resolvers.
pub(crate) struct Resolver<'a> {
    pub(crate) params: &'a ParamsFile,
    pub(crate) date: String,
    pub(crate) unverified: Vec<String>,
}

impl<'a> Resolver<'a> {
    pub(crate) fn bad(group: &str, name: &str) -> RulesError {
        RulesError::BadParameter {
            path: format!("{group}.{name}"),
        }
    }

    /// The entry in force on the date: the last one with `effective_from <=
    /// date` and no `effective_to` before it (ISO dates compare as strings).
    pub(crate) fn entry(&mut self, group: &str, name: &str) -> Result<&'a ParamEntry, RulesError> {
        let path = format!("{group}.{name}");
        let date = self.date.as_str();
        let entry = self
            .params
            .entries(group, name)
            .and_then(|entries| {
                entries.iter().rev().find(|e| {
                    e.effective_from.as_deref().is_some_and(|f| f <= date)
                        && e.effective_to.as_deref().is_none_or(|t| date <= t)
                })
            })
            .ok_or_else(|| RulesError::MissingParameter {
                path: path.clone(),
                date: self.date.clone(),
            })?;
        if entry.status != ParamStatus::Verified && !self.unverified.contains(&path) {
            self.unverified.push(path);
        }
        Ok(entry)
    }

    pub(crate) fn value(
        &mut self,
        group: &str,
        name: &str,
        field: Option<&str>,
    ) -> Result<&'a Value, RulesError> {
        let entry = self.entry(group, name)?;
        match field {
            None => Ok(&entry.value),
            Some(f) => entry.value.get(f).ok_or_else(|| Self::bad(group, name)),
        }
    }

    pub(crate) fn int(
        &mut self,
        group: &str,
        name: &str,
        field: Option<&str>,
    ) -> Result<i64, RulesError> {
        let value = self.value(group, name, field)?;
        value
            .as_i64()
            .filter(|v| *v >= 0)
            .ok_or_else(|| Self::bad(group, name))
    }

    pub(crate) fn bp(
        &mut self,
        group: &str,
        name: &str,
        field: Option<&str>,
    ) -> Result<RateBp, RulesError> {
        let v = self.int(group, name, field)?;
        u32::try_from(v)
            .map(RateBp)
            .map_err(|_| Self::bad(group, name))
    }

    /// `"HH:MM"` as a minute of day.
    fn clock_time(&mut self, group: &str, name: &str, field: &str) -> Result<i64, RulesError> {
        let value = self.value(group, name, Some(field))?;
        let parsed = value.as_str().and_then(|s| {
            let (h, m) = s.split_once(':')?;
            let (h, m) = (h.parse::<i64>().ok()?, m.parse::<i64>().ok()?);
            ((0..24).contains(&h) && (0..60).contains(&m)).then_some(h * 60 + m)
        });
        parsed.ok_or_else(|| Self::bad(group, name))
    }
}

/// What kind of minute a bucket holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BucketKind {
    /// Within the day and week standard, outside the rest window.
    Regular,
    /// Beyond the day or week standard.
    Overtime,
    /// Within the standard, inside the weekly rest window.
    RestDay,
    /// Beyond the standard, inside the weekly rest window (rate unverified).
    RestDayOvertime,
}

/// Minutes paid at one rate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Bucket {
    pub kind: BucketKind,
    pub rate_bp: RateBp,
    pub minutes: Minutes,
}

/// A non-blocking finding, shown next to the totals.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Warning {
    /// No rate in force on this work day: its minutes are priced at 0.
    MissingRate { workplace_id: i64, date: Date },
    /// The day exceeds the legal maximum including overtime.
    DayOverLegalMaximum {
        workplace_id: i64,
        date: Date,
        minutes: i64,
    },
    /// The week's overtime exceeds the legal weekly maximum.
    WeeklyOvertimeOverLegalMaximum {
        workplace_id: i64,
        week_start: Date,
        minutes: i64,
    },
    /// Two shifts of one work day overlap: both are counted.
    OverlappingShifts { workplace_id: i64, date: Date },
    /// Overtime during the weekly rest was priced at max(tier, rest rate);
    /// the real rate is `to_verify` in the parameter file.
    RestDayOvertimeRateUnverified { workplace_id: i64, date: Date },
}

impl Warning {
    /// The local date the warning is about.
    #[must_use]
    pub fn date(&self) -> Date {
        match self {
            Self::MissingRate { date, .. }
            | Self::DayOverLegalMaximum { date, .. }
            | Self::OverlappingShifts { date, .. }
            | Self::RestDayOvertimeRateUnverified { date, .. } => *date,
            Self::WeeklyOvertimeOverLegalMaximum { week_start, .. } => *week_start,
        }
    }
}

/// One work day of one workplace, classified and priced.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Workday {
    pub workplace_id: i64,
    /// Local date the day's shifts started on.
    pub date: Date,
    /// First day of the work week (the day after the rest day).
    pub week_start: Date,
    /// Night work day (law s.1).
    pub night_work: bool,
    pub worked_minutes: Minutes,
    /// Buckets sorted by kind then rate; minutes sum to `worked_minutes`.
    pub buckets: Vec<Bucket>,
    /// The rate in force on `date`, if any.
    pub hourly_rate_agorot: Option<Agorot>,
    /// See [`crate::gross`] for the rounding rule.
    pub gross_agorot: Agorot,
    #[serde(skip)]
    pub(crate) chunks: Vec<Chunk>,
}

/// Minutes of one shift paid at one rate (internal; carries the shift's
/// pay adjustment for pricing).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Chunk {
    pub kind: BucketKind,
    pub rate_bp: RateBp,
    pub minutes: i64,
    pub adjustment_bp: i32,
}

/// A run of minutes of one shift with constant night/rest classification.
#[derive(Debug, Clone, Copy)]
struct Piece {
    /// First UTC minute.
    start: i64,
    len: i64,
    night: bool,
    rest: bool,
    adjustment_bp: i32,
}

/// Result of [`classify`]: unpriced work days plus findings.
pub(crate) struct Classified {
    pub days: Vec<Workday>,
    pub warnings: Vec<Warning>,
    pub unverified: BTreeSet<String>,
}

/// Classifies every shift's minutes (steps 1–8 of the module docs).
/// `gross_agorot` and `hourly_rate_agorot` are left empty for
/// [`crate::gross`].
pub(crate) fn classify(
    params: &ParamsFile,
    time_zone_name: &str,
    workplaces: &[WorkplaceRules],
    shifts: &[ShiftInput],
) -> Result<Classified, RulesError> {
    let tz = time_zone(time_zone_name)?;
    let mut ids = BTreeSet::new();
    let mut holiday_ranges = Vec::with_capacity(workplaces.len());
    for wp in workplaces {
        wp.validate()?;
        if !ids.insert(wp.id) {
            return Err(RulesError::DuplicateWorkplace(wp.id));
        }
        holiday_ranges.push(wp.holiday_ranges()?);
    }

    let mut cache = ParamsCache {
        params,
        by_date: BTreeMap::new(),
    };
    // (workplace index, work day) -> pieces.
    let mut grouped: BTreeMap<(usize, Date), Vec<Piece>> = BTreeMap::new();
    for (index, shift) in shifts.iter().enumerate() {
        let wp_index = workplaces
            .iter()
            .position(|w| w.id == shift.workplace_id)
            .ok_or(RulesError::UnknownWorkplace {
                index,
                workplace_id: shift.workplace_id,
            })?;
        let (start, end) =
            shift_minutes(shift).map_err(|problem| RulesError::InvalidShift { index, problem })?;
        if start == end {
            continue;
        }
        let date = date_of_local_minute(local_minute(&tz, start)?)?;
        let hours = cache.get(date)?;
        let pieces = grouped.entry((wp_index, date)).or_default();
        build_pieces(
            &tz,
            hours,
            &workplaces[wp_index],
            &holiday_ranges[wp_index],
            shift.pay_adjustment_bp,
            start,
            end,
            pieces,
        )?;
    }

    let mut out = Classified {
        days: Vec::new(),
        warnings: Vec::new(),
        unverified: BTreeSet::new(),
    };
    let mut week = WeekState::default();
    for ((wp_index, date), mut pieces) in grouped {
        let wp = &workplaces[wp_index];
        let hours = cache.get(date)?;
        out.unverified.extend(hours.unverified.iter().cloned());
        let week_start = week_start(date, wp.rest_day)?;
        if week.key != Some((wp_index, week_start)) {
            week.finish(hours, &mut out.warnings);
            week = WeekState {
                key: Some((wp_index, week_start)),
                workplace_id: wp.id,
                ..WeekState::default()
            };
        }
        pieces.sort_by_key(|p| p.start);
        let day = classify_day(hours, wp, date, week_start, &pieces, &mut week, &mut out)?;
        out.days.push(day);
    }
    if let Some(hours) = cache.by_date.values().next() {
        week.finish(hours, &mut out.warnings);
    }
    Ok(out)
}

struct ParamsCache<'a> {
    params: &'a ParamsFile,
    by_date: BTreeMap<Date, HoursParams>,
}

impl ParamsCache<'_> {
    fn get(&mut self, date: Date) -> Result<&HoursParams, RulesError> {
        if !self.by_date.contains_key(&date) {
            let resolved = HoursParams::resolve(self.params, date)?;
            self.by_date.insert(date, resolved);
        }
        self.by_date.get(&date).ok_or(RulesError::OutOfRange)
    }
}

#[derive(Default)]
struct WeekState {
    key: Option<(usize, Date)>,
    workplace_id: i64,
    regular_minutes: i64,
    overtime_minutes: i64,
}

impl WeekState {
    fn finish(&self, hours: &HoursParams, warnings: &mut Vec<Warning>) {
        if let Some((_, week_start)) = self.key
            && self.overtime_minutes > hours.max_week_overtime_minutes
        {
            warnings.push(Warning::WeeklyOvertimeOverLegalMaximum {
                workplace_id: self.workplace_id,
                week_start,
                minutes: self.overtime_minutes,
            });
        }
    }
}

/// Floored UTC minutes `[start, end)` of the paid part of a shift.
fn shift_minutes(shift: &ShiftInput) -> Result<(i64, i64), ShiftProblem> {
    if shift.end_utc <= shift.start_utc {
        return Err(ShiftProblem::EndNotAfterStart);
    }
    if shift.break_minutes < 0 {
        return Err(ShiftProblem::NegativeBreak);
    }
    if shift.pay_adjustment_bp
        < -i32::try_from(BASE_RATE_BP.0).map_err(|_| ShiftProblem::OutOfRange)?
    {
        return Err(ShiftProblem::AdjustmentBelowMinus100);
    }
    let start = shift.start_utc.div_euclid(60);
    let end = shift.end_utc.div_euclid(60);
    if end - start > MAX_SHIFT_MINUTES {
        return Err(ShiftProblem::TooLong);
    }
    let paid_end = end - shift.break_minutes;
    if paid_end < start {
        return Err(ShiftProblem::BreakLongerThanShift);
    }
    Ok((start, paid_end))
}

/// Appends the shift's minutes as runs of constant (night, rest) class.
/// Each minute is classified by its own local time, so clock changes and
/// midnight crossings need no special case.
#[allow(clippy::too_many_arguments)]
fn build_pieces(
    tz: &TimeZone,
    hours: &HoursParams,
    wp: &WorkplaceRules,
    holidays: &[(i64, i64)],
    adjustment_bp: i32,
    start: i64,
    end: i64,
    out: &mut Vec<Piece>,
) -> Result<(), RulesError> {
    let mut current: Option<Piece> = None;
    for minute in start..end {
        let local = local_minute(tz, minute)?;
        let rest = wp.in_rest(local) || holidays.iter().any(|&(s, e)| (s..e).contains(&local));
        let night = hours.in_night(local);
        match current.as_mut() {
            Some(p) if p.night == night && p.rest == rest => p.len += 1,
            _ => {
                out.extend(current.take());
                current = Some(Piece {
                    start: minute,
                    len: 1,
                    night,
                    rest,
                    adjustment_bp,
                });
            }
        }
    }
    out.extend(current);
    Ok(())
}

/// The first day of the work week containing `date`: the day after the rest day.
fn week_start(date: Date, rest_day: Weekday) -> Result<Date, RulesError> {
    let back = (sunday_zero(date.weekday()) - sunday_zero(rest_day) - 1).rem_euclid(7);
    add_days(date, -back)
}

fn day_standard(hours: &HoursParams, wp: &WorkplaceRules, date: Date) -> i64 {
    let weekday = date.weekday();
    let o = &wp.overrides;
    match wp.week_type {
        WeekType::FiveDay if wp.five_day_short_day == Some(weekday) => hours.five_day_short_minutes,
        WeekType::FiveDay => o
            .daily_standard_minutes
            .unwrap_or(hours.five_day_regular_minutes),
        WeekType::SixDay if weekday == wp.rest_day.previous() => o
            .daily_standard_before_rest_minutes
            .unwrap_or(hours.six_day_before_rest_minutes),
        WeekType::SixDay => o
            .daily_standard_minutes
            .unwrap_or(hours.six_day_regular_minutes),
    }
}

fn classify_day(
    hours: &HoursParams,
    wp: &WorkplaceRules,
    date: Date,
    week_start: Date,
    pieces: &[Piece],
    week: &mut WeekState,
    out: &mut Classified,
) -> Result<Workday, RulesError> {
    let worked: i64 = pieces.iter().map(|p| p.len).sum();
    let night_minutes: i64 = pieces.iter().filter(|p| p.night).map(|p| p.len).sum();
    let night_work = night_minutes >= hours.night_min_minutes_in_window;
    let o = &wp.overrides;

    let mut standard = day_standard(hours, wp, date);
    if night_work {
        standard = o
            .night_day_standard_minutes
            .unwrap_or_else(|| standard.min(hours.night_day_minutes));
    }
    let weekly = o
        .weekly_standard_minutes
        .unwrap_or(hours.weekly_standard_minutes);
    let counted = if o.weekly_counts_all_hours {
        week.regular_minutes + week.overtime_minutes
    } else {
        week.regular_minutes
    };
    let quota = if night_work && !o.weekly_counts_all_hours {
        standard
    } else {
        standard.min((weekly - counted).max(0))
    };
    week.regular_minutes += worked.min(quota);
    week.overtime_minutes += (worked - quota).max(0);

    if pieces
        .windows(2)
        .any(|w| w[1].start < w[0].start + w[0].len)
    {
        out.warnings.push(Warning::OverlappingShifts {
            workplace_id: wp.id,
            date,
        });
    }
    if worked > hours.max_day_minutes {
        out.warnings.push(Warning::DayOverLegalMaximum {
            workplace_id: wp.id,
            date,
            minutes: worked,
        });
    }

    let rates = DayRates {
        tiers: wp
            .overrides
            .overtime_tiers
            .as_deref()
            .unwrap_or(&hours.overtime_tiers),
        rest: wp.overrides.rest_day_rate_bp.unwrap_or(hours.rest_rate_bp),
        night_premium: wp.overrides.night_premium_bp.unwrap_or_default(),
        rest_tiers: wp.overrides.rest_overtime_tiers.as_deref(),
    };
    let chunks = split_day(pieces, quota, &rates).ok_or(RulesError::OutOfRange)?;
    if rates.rest_tiers.is_none() && chunks.iter().any(|c| c.kind == BucketKind::RestDayOvertime) {
        out.unverified.insert(REST_OVERTIME_PARAM.to_owned());
        out.warnings.push(Warning::RestDayOvertimeRateUnverified {
            workplace_id: wp.id,
            date,
        });
    }
    Ok(Workday {
        workplace_id: wp.id,
        date,
        week_start,
        night_work,
        worked_minutes: Minutes(worked),
        buckets: buckets_of(&chunks),
        hourly_rate_agorot: None,
        gross_agorot: Agorot(0),
        chunks,
    })
}

struct DayRates<'a> {
    tiers: &'a [OvertimeTier],
    rest: RateBp,
    night_premium: RateBp,
    rest_tiers: Option<&'a [OvertimeTier]>,
}

/// The tier in force at overtime minute `index` and how many minutes it
/// still lasts. `None` if no tier starts at 0 (validated earlier).
fn tier_at(tiers: &[OvertimeTier], index: i64) -> Option<(RateBp, i64)> {
    let tier = tiers
        .iter()
        .rposition(|t| t.after_overtime_minutes <= index)?;
    let run = tiers
        .get(tier + 1)
        .map_or(i64::MAX, |next| next.after_overtime_minutes - index);
    Some((tiers[tier].rate_bp, run))
}

/// Walks the day's minutes in order: the first `quota` are regular, the rest
/// overtime by tier. `None` only on a rate overflow.
fn split_day(pieces: &[Piece], quota: i64, rates: &DayRates<'_>) -> Option<Vec<Chunk>> {
    let mut chunks = Vec::new();
    let mut position = 0;
    for piece in pieces {
        let mut done = 0;
        while done < piece.len {
            let (overtime, base, rest_base, run) = if position < quota {
                (false, BASE_RATE_BP, None, quota - position)
            } else {
                let index = position - quota;
                let (base, run) = tier_at(rates.tiers, index)?;
                match rates.rest_tiers {
                    Some(rest_tiers) => {
                        let (rest_rate, rest_run) = tier_at(rest_tiers, index)?;
                        (true, base, Some(rest_rate), run.min(rest_run))
                    }
                    None => (true, base, None, run),
                }
            };
            let minutes = run.min(piece.len - done);
            let (kind, mut rate) = match (piece.rest, overtime) {
                (false, false) => (BucketKind::Regular, base),
                (false, true) => (BucketKind::Overtime, base),
                (true, false) => (BucketKind::RestDay, base.max(rates.rest)),
                (true, true) => (
                    BucketKind::RestDayOvertime,
                    rest_base.unwrap_or_else(|| base.max(rates.rest)),
                ),
            };
            if piece.night {
                rate = RateBp(rate.0.checked_add(rates.night_premium.0)?);
            }
            chunks.push(Chunk {
                kind,
                rate_bp: rate,
                minutes,
                adjustment_bp: piece.adjustment_bp,
            });
            position += minutes;
            done += minutes;
        }
    }
    Some(chunks)
}

/// Sums chunks into buckets keyed by (kind, rate), sorted.
pub(crate) fn buckets_of(chunks: &[Chunk]) -> Vec<Bucket> {
    let mut map: BTreeMap<(BucketKind, RateBp), i64> = BTreeMap::new();
    for c in chunks {
        *map.entry((c.kind, c.rate_bp)).or_default() += c.minutes;
    }
    map.into_iter()
        .map(|((kind, rate_bp), minutes)| Bucket {
            kind,
            rate_bp,
            minutes: Minutes(minutes),
        })
        .collect()
}
