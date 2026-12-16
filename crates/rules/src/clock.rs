//! Time-zone helpers. The tz database is compiled into the binary
//! (`jiff` feature `tzdb-bundle-always`), so nothing here reads the system.
//!
//! Instants are unix seconds (UTC). Inside the engine they are floored to
//! whole UTC minutes; Asia/Jerusalem offsets are whole hours, so a whole UTC
//! minute is also a whole local minute.

use jiff::Timestamp;
use jiff::civil::{Date, Weekday};
use jiff::tz::TimeZone;
use serde::Serialize;

use crate::error::RulesError;
use crate::money::Minutes;

/// Minutes in a calendar day (calendar constant, not a labour rule).
pub(crate) const MINUTES_PER_DAY: i64 = 1_440;
/// Minutes in a calendar week.
pub(crate) const MINUTES_PER_WEEK: i64 = 7 * MINUTES_PER_DAY;

const EPOCH: Date = jiff::civil::date(1970, 1, 1);
/// 1970-01-01 was a Thursday: Sunday-zero offset 4.
const EPOCH_WEEKDAY_SUNDAY_ZERO: i64 = 4;

/// Looks a zone up in the bundled tz database, for example `Asia/Jerusalem`.
///
/// # Errors
///
/// [`RulesError::UnknownTimeZone`] if the name is not in the database.
pub fn time_zone(name: &str) -> Result<TimeZone, RulesError> {
    jiff::tz::db()
        .get(name)
        .map_err(|_| RulesError::UnknownTimeZone(name.to_owned()))
}

/// Local wall-clock minutes since 1970-01-01T00:00 local, for a UTC minute.
pub(crate) fn local_minute(tz: &TimeZone, utc_minute: i64) -> Result<i64, RulesError> {
    let seconds = utc_minute.checked_mul(60).ok_or(RulesError::OutOfRange)?;
    let ts = Timestamp::from_second(seconds).map_err(|_| RulesError::OutOfRange)?;
    let offset_seconds = i64::from(tz.to_offset(ts).seconds());
    Ok(utc_minute + offset_seconds.div_euclid(60))
}

/// The local calendar date of a local minute count.
pub(crate) fn date_of_local_minute(local: i64) -> Result<Date, RulesError> {
    add_days(EPOCH, local.div_euclid(MINUTES_PER_DAY))
}

/// Sunday-zero weekday (0 = Sunday … 6 = Saturday) of a local minute count.
pub(crate) fn weekday_of_local_minute(local: i64) -> i64 {
    (local.div_euclid(MINUTES_PER_DAY) + EPOCH_WEEKDAY_SUNDAY_ZERO).rem_euclid(7)
}

/// Sunday-zero index of a weekday.
pub(crate) fn sunday_zero(weekday: Weekday) -> i64 {
    i64::from(weekday.to_sunday_zero_offset())
}

/// Local minute count of `minute_of_day` on `date` (same scale as
/// [`local_minute`]).
pub(crate) fn local_minute_at(date: Date, minute_of_day: i64) -> Result<i64, RulesError> {
    let days = date
        .since((jiff::Unit::Day, EPOCH))
        .map_err(|_| RulesError::OutOfRange)?
        .get_days();
    Ok(i64::from(days) * MINUTES_PER_DAY + minute_of_day)
}

/// `date` plus `days` (negative allowed).
pub(crate) fn add_days(date: Date, days: i64) -> Result<Date, RulesError> {
    let span = jiff::Span::new()
        .try_days(days)
        .map_err(|_| RulesError::OutOfRange)?;
    date.checked_add(span).map_err(|_| RulesError::OutOfRange)
}

/// The UTC instant (unix seconds) of local midnight at the start of `date`.
///
/// # Errors
///
/// [`RulesError::OutOfRange`] for a date outside the supported range.
pub fn local_midnight_utc(tz: &TimeZone, date: Date) -> Result<i64, RulesError> {
    tz.to_timestamp(date.at(0, 0, 0, 0))
        .map(Timestamp::as_second)
        .map_err(|_| RulesError::OutOfRange)
}

/// First and last day of a calendar month.
///
/// # Errors
///
/// [`RulesError::OutOfRange`] for an invalid year or month.
pub fn month_range(year: i16, month: i8) -> Result<(Date, Date), RulesError> {
    let first = Date::new(year, month, 1).map_err(|_| RulesError::OutOfRange)?;
    Ok((first, first.last_of_month()))
}

/// The UTC range `[start, end)` (unix seconds) of shift **start** instants
/// the backend must load to compute totals for `from..=to`.
///
/// Weekly overtime depends on the earlier days of the same week, so the
/// range reaches one full week before `from` (and one day after `to`, so a
/// shift that started on `to` is never missed). Extra shifts are harmless:
/// [`crate::compute_totals`] reports only work days inside the period.
///
/// # Errors
///
/// [`RulesError::UnknownTimeZone`], or [`RulesError::OutOfRange`].
pub fn shift_query_range(
    time_zone_name: &str,
    from: Date,
    to: Date,
) -> Result<(i64, i64), RulesError> {
    let tz = time_zone(time_zone_name)?;
    let start = local_midnight_utc(&tz, add_days(from, -7)?)?;
    let end = local_midnight_utc(&tz, add_days(to, 1)?)?;
    Ok((start, end))
}

/// Minutes of a time span that fall on one local calendar date.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct DayMinutes {
    pub date: Date,
    pub minutes: Minutes,
}

/// Splits `[start_utc, end_utc)` at local midnights, for calendar display.
///
/// Both instants are floored to whole UTC minutes first (as in the engine),
/// so the parts always sum to `floor(end/60) - floor(start/60)` minutes.
/// On a clock-change day the local day has 23 or 25 hours; the split uses
/// real (UTC) minutes. The break is not subtracted here.
///
/// # Errors
///
/// [`RulesError::UnknownTimeZone`], or [`RulesError::OutOfRange`] for
/// instants outside the supported range. An end before the start returns
/// an empty list.
pub fn split_at_local_midnight(
    time_zone_name: &str,
    start_utc: i64,
    end_utc: i64,
) -> Result<Vec<DayMinutes>, RulesError> {
    let tz = time_zone(time_zone_name)?;
    let mut cursor = start_utc.div_euclid(60);
    let end = end_utc.div_euclid(60);
    let mut out = Vec::new();
    while cursor < end {
        let date = date_of_local_minute(local_minute(&tz, cursor)?)?;
        let next_midnight = local_midnight_utc(&tz, add_days(date, 1)?)?.div_euclid(60);
        let part_end = end.min(next_midnight);
        out.push(DayMinutes {
            date,
            minutes: Minutes(part_end - cursor),
        });
        cursor = part_end;
    }
    Ok(out)
}
