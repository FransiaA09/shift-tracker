//! Dates, instants and the display zone.
//!
//! Instants are stored as UTC unix seconds and exchanged as ISO-8601 UTC strings
//! (`2026-12-16T06:00:00Z`). Calendar dates (`YYYY-MM-DD`) are Asia/Jerusalem dates.

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;

/// The display zone of the app (CLAUDE.md invariant).
pub const DISPLAY_ZONE: &str = "Asia/Jerusalem";

/// The display zone, from the tz database compiled into the binary.
///
/// # Panics
/// Never in practice: the zone is part of the bundled tz database (checked by a unit test).
#[must_use]
pub fn zone() -> TimeZone {
    TimeZone::get(DISPLAY_ZONE).expect("Asia/Jerusalem is in the bundled tz database")
}

/// Parses a strict `YYYY-MM-DD` calendar date.
#[must_use]
pub fn parse_date(text: &str) -> Option<Date> {
    let b = text.as_bytes();
    let shape_ok = b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit());
    if !shape_ok {
        return None;
    }
    let year: i16 = text[0..4].parse().ok()?;
    let month: i8 = text[5..7].parse().ok()?;
    let day: i8 = text[8..10].parse().ok()?;
    Date::new(year, month, day).ok()
}

/// Parses a strict `YYYY-MM` month into its first day.
#[must_use]
pub fn parse_month(text: &str) -> Option<Date> {
    if text.len() != 7 {
        return None;
    }
    parse_date(&format!("{text}-01"))
}

/// Formats the month of `date` as `YYYY-MM`.
#[must_use]
pub fn format_month(date: Date) -> String {
    format!("{:04}-{:02}", date.year(), date.month())
}

/// Formats a date as `YYYY-MM-DD`.
#[must_use]
pub fn format_date(date: Date) -> String {
    format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day())
}

/// Parses an ISO-8601 instant with an offset (`Z` or `+hh:mm`) into unix seconds.
/// Sub-second digits (as sent by `Date.prototype.toISOString`) are dropped, rounding down.
#[must_use]
pub fn parse_instant(text: &str) -> Option<i64> {
    if text.len() > 64 {
        return None;
    }
    let ts: Timestamp = text.parse().ok()?;
    Some(ts.as_second())
}

/// Formats unix seconds as an ISO-8601 UTC string with second precision.
#[must_use]
pub fn format_instant(secs: i64) -> String {
    Timestamp::from_second(secs).map_or_else(|_| String::new(), |ts| format!("{ts:.0}"))
}

/// Unix seconds of local midnight at the start of `date` in the display zone.
#[must_use]
pub fn local_midnight(date: Date) -> Option<i64> {
    date.to_zoned_datetime(zone())
        .ok()
        .map(|z| z.timestamp().as_second())
}

/// The display-zone calendar date at unix second `secs`.
#[must_use]
pub fn local_date(secs: i64) -> Option<Date> {
    Timestamp::from_second(secs)
        .ok()
        .map(|ts| ts.to_zoned_datetime(zone()).date())
}

/// Value of `key` in a raw query string (`a=1&b=2`). Only plain ASCII values are expected
/// (dates, years), so no percent-decoding is done: an encoded value simply fails validation.
#[must_use]
pub fn query_param<'q>(query: Option<&'q str>, key: &str) -> Option<&'q str> {
    query?
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(k, _)| *k == key)
        .map(|(_, v)| v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zone_is_bundled() {
        let _ = zone();
    }

    #[test]
    fn dates_are_strict() {
        assert!(parse_date("2026-12-16").is_some());
        for bad in [
            "2026-2-16",
            "2026-02-30",
            "20261216",
            "2026-12-16T00:00",
            "+026-12-16",
        ] {
            assert!(parse_date(bad).is_none(), "{bad}");
        }
        assert_eq!(format_date(parse_date("2026-01-05").unwrap()), "2026-01-05");
        assert_eq!(format_month(parse_month("2026-02").unwrap()), "2026-02");
        for bad in ["2026-13", "2026-2", "2026-02-01", "202602", "2026-0x"] {
            assert!(parse_month(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn instants_round_trip_in_utc() {
        let s = parse_instant("2026-12-16T06:00:00Z").unwrap();
        assert_eq!(format_instant(s), "2026-12-16T06:00:00Z");
        assert_eq!(parse_instant("2026-12-16T08:00:00+02:00"), Some(s));
        assert_eq!(parse_instant("2026-12-16T06:00:00.999Z"), Some(s));
        assert!(
            parse_instant("2026-12-16T06:00:00").is_none(),
            "offset required"
        );
        assert!(parse_instant("yesterday").is_none());
    }

    #[test]
    fn jerusalem_midnight_follows_dst() {
        // Winter: UTC+2. Summer: UTC+3.
        let winter = local_midnight(parse_date("2026-12-16").unwrap()).unwrap();
        assert_eq!(format_instant(winter), "2026-12-15T22:00:00Z");
        let summer = local_midnight(parse_date("2026-07-01").unwrap()).unwrap();
        assert_eq!(format_instant(summer), "2026-06-30T21:00:00Z");
        assert_eq!(
            format_date(local_date(winter).unwrap()),
            "2026-12-16",
            "midnight belongs to the new day"
        );
    }

    #[test]
    fn query_params() {
        let q = Some("from=2026-12-01&to=2026-12-31");
        assert_eq!(query_param(q, "to"), Some("2026-12-31"));
        assert_eq!(query_param(q, "year"), None);
        assert_eq!(query_param(None, "to"), None);
    }
}
