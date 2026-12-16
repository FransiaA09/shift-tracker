//! `GET /api/holidays` (T2.5): Israeli holidays from a static table for 2026 and 2027.
//!
//! Dates are the Asia/Jerusalem day of the holiday itself (it begins at sunset the evening
//! before, which is listed as `eve` where work customarily ends early).
//! Established: every Gregorian date below was checked against ICU's Hebrew calendar
//! (`Intl.DateTimeFormat('en-u-ca-hebrew')`) on 2026-12-16, including the Memorial Day /
//! Independence Day weekday postponement rules (none apply in 2026 or 2027).
//! `kind`: `rest_day` (statutory day of rest), `eve`, `chol_hamoed`, `observance` (no day off).
//! Which days earn holiday pay is decided by crates/rules, not by this table.

use axum::Json;
use axum::extract::RawQuery;
use jiff::civil::Date;
use serde::Serialize;

use crate::auth::handlers::ApiError;
use crate::time::{format_date, parse_date, query_param};

/// First and last year the table covers.
pub const COVERED_YEARS: (i16, i16) = (2026, 2027);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Holiday {
    pub date: String,
    /// Stable identifier, for the web app's own strings.
    pub key: &'static str,
    pub name_he: &'static str,
    pub kind: &'static str,
}

/// `(first date, number of days, key, Hebrew name, kind)`.
type Row = (&'static str, u8, &'static str, &'static str, &'static str);

const REST: &str = "rest_day";
const EVE: &str = "eve";
const MOED: &str = "chol_hamoed";
const OBS: &str = "observance";

const TABLE: &[Row] = &[
    // 2026 (5786-5787)
    ("2026-02-02", 1, "tu_bishvat", "ט״ו בשבט", OBS),
    ("2026-03-03", 1, "purim", "פורים", OBS),
    ("2026-03-04", 1, "shushan_purim", "שושן פורים", OBS),
    ("2026-04-01", 1, "pesach_eve", "ערב פסח", EVE),
    ("2026-04-02", 1, "pesach", "פסח", REST),
    ("2026-04-03", 5, "pesach_chol_hamoed", "חול המועד פסח", MOED),
    ("2026-04-08", 1, "pesach_seventh", "שביעי של פסח", REST),
    ("2026-04-14", 1, "yom_hashoah", "יום השואה", OBS),
    ("2026-04-21", 1, "yom_hazikaron", "יום הזיכרון", OBS),
    ("2026-04-22", 1, "yom_haatzmaut", "יום העצמאות", REST),
    ("2026-05-05", 1, "lag_baomer", "ל״ג בעומר", OBS),
    ("2026-05-15", 1, "yom_yerushalayim", "יום ירושלים", OBS),
    ("2026-05-21", 1, "shavuot_eve", "ערב שבועות", EVE),
    ("2026-05-22", 1, "shavuot", "שבועות", REST),
    ("2026-07-23", 1, "tisha_bav", "תשעה באב", OBS),
    ("2026-09-11", 1, "rosh_hashana_eve", "ערב ראש השנה", EVE),
    ("2026-09-12", 2, "rosh_hashana", "ראש השנה", REST),
    ("2026-09-20", 1, "yom_kippur_eve", "ערב יום כיפור", EVE),
    ("2026-09-21", 1, "yom_kippur", "יום כיפור", REST),
    ("2026-09-25", 1, "sukkot_eve", "ערב סוכות", EVE),
    ("2026-09-26", 1, "sukkot", "סוכות", REST),
    (
        "2026-09-27",
        5,
        "sukkot_chol_hamoed",
        "חול המועד סוכות",
        MOED,
    ),
    ("2026-10-02", 1, "hoshana_raba", "הושענא רבה", EVE),
    (
        "2026-10-03",
        1,
        "shemini_atzeret",
        "שמיני עצרת ושמחת תורה",
        REST,
    ),
    ("2026-12-05", 8, "chanukah", "חנוכה", OBS),
    // 2027 (5787-5788)
    ("2027-01-23", 1, "tu_bishvat", "ט״ו בשבט", OBS),
    ("2027-03-23", 1, "purim", "פורים", OBS),
    ("2027-03-24", 1, "shushan_purim", "שושן פורים", OBS),
    ("2027-04-21", 1, "pesach_eve", "ערב פסח", EVE),
    ("2027-04-22", 1, "pesach", "פסח", REST),
    ("2027-04-23", 5, "pesach_chol_hamoed", "חול המועד פסח", MOED),
    ("2027-04-28", 1, "pesach_seventh", "שביעי של פסח", REST),
    ("2027-05-04", 1, "yom_hashoah", "יום השואה", OBS),
    ("2027-05-11", 1, "yom_hazikaron", "יום הזיכרון", OBS),
    ("2027-05-12", 1, "yom_haatzmaut", "יום העצמאות", REST),
    ("2027-05-25", 1, "lag_baomer", "ל״ג בעומר", OBS),
    ("2027-06-04", 1, "yom_yerushalayim", "יום ירושלים", OBS),
    ("2027-06-10", 1, "shavuot_eve", "ערב שבועות", EVE),
    ("2027-06-11", 1, "shavuot", "שבועות", REST),
    ("2027-08-12", 1, "tisha_bav", "תשעה באב", OBS),
    ("2027-10-01", 1, "rosh_hashana_eve", "ערב ראש השנה", EVE),
    ("2027-10-02", 2, "rosh_hashana", "ראש השנה", REST),
    ("2027-10-10", 1, "yom_kippur_eve", "ערב יום כיפור", EVE),
    ("2027-10-11", 1, "yom_kippur", "יום כיפור", REST),
    ("2027-10-15", 1, "sukkot_eve", "ערב סוכות", EVE),
    ("2027-10-16", 1, "sukkot", "סוכות", REST),
    (
        "2027-10-17",
        5,
        "sukkot_chol_hamoed",
        "חול המועד סוכות",
        MOED,
    ),
    ("2027-10-22", 1, "hoshana_raba", "הושענא רבה", EVE),
    (
        "2027-10-23",
        1,
        "shemini_atzeret",
        "שמיני עצרת ושמחת תורה",
        REST,
    ),
    // Chanukah 5788 runs to 2028-01-01; the table stops at the end of 2027.
    ("2027-12-25", 7, "chanukah", "חנוכה", OBS),
];

/// Every holiday day in the table, in date order.
#[must_use]
pub fn all() -> Vec<(Date, Holiday)> {
    let mut out = Vec::new();
    for &(first, days, key, name_he, kind) in TABLE {
        let Some(mut date) = parse_date(first) else {
            continue;
        };
        for _ in 0..days {
            out.push((
                date,
                Holiday {
                    date: format_date(date),
                    key,
                    name_he,
                    kind,
                },
            ));
            match date.tomorrow() {
                Ok(next) => date = next,
                Err(_) => break,
            }
        }
    }
    out.sort_by_key(|(d, _)| *d);
    out
}

/// Holiday rest blocks for pay (owner, D16): consecutive `rest_day` dates merged
/// (Rosh Hashana = two days); Pesach's first day also covers the next day, as the
/// owner's workplace pays Pesach like Rosh Hashana. Eves, chol hamoed and
/// observances (Chanukah, Purim, ...) are not rest. Yom Kippur is an ordinary holiday.
#[must_use]
pub fn rest_blocks() -> Vec<shift_rules::HolidayBlock> {
    let mut blocks: Vec<shift_rules::HolidayBlock> = Vec::new();
    for (date, h) in all().into_iter().filter(|(_, h)| h.kind == REST) {
        let last = if h.key == "pesach" {
            date.tomorrow().unwrap_or(date)
        } else {
            date
        };
        match blocks.last_mut() {
            Some(b) if b.last.tomorrow().is_ok_and(|next| next >= date) => {
                b.last = b.last.max(last);
            }
            _ => blocks.push(shift_rules::HolidayBlock { first: date, last }),
        }
    }
    blocks
}

/// Holidays from `from` to `to`, inclusive.
#[must_use]
pub fn between(from: Date, to: Date) -> Vec<Holiday> {
    all()
        .into_iter()
        .filter(|(d, _)| *d >= from && *d <= to)
        .map(|(_, h)| h)
        .collect()
}

/// `GET /api/holidays?year=YYYY` or `?from=YYYY-MM-DD&to=YYYY-MM-DD` → `Holiday[]`.
/// Years outside [`COVERED_YEARS`] give an empty list.
///
/// # Errors
/// 422 `invalid_query` for a missing or malformed year or range.
pub async fn list(RawQuery(query): RawQuery) -> Result<Json<Vec<Holiday>>, ApiError> {
    let q = query.as_deref();
    let bad = || ApiError::InvalidInput("invalid_query");
    let (from, to) = if let Some(year) = query_param(q, "year") {
        let year: i16 = year
            .parse()
            .ok()
            .filter(|y| (1900..=2200).contains(y))
            .ok_or_else(bad)?;
        (
            Date::new(year, 1, 1).map_err(|_| bad())?,
            Date::new(year, 12, 31).map_err(|_| bad())?,
        )
    } else {
        let from = query_param(q, "from")
            .and_then(parse_date)
            .ok_or_else(bad)?;
        let to = query_param(q, "to").and_then(parse_date).ok_or_else(bad)?;
        if to < from {
            return Err(bad());
        }
        (from, to)
    };
    Ok(Json(between(from, to)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_well_formed() {
        let all = all();
        assert!(TABLE.iter().all(|r| parse_date(r.0).is_some()));
        assert!(all.windows(2).all(|w| w[0].0 < w[1].0), "no duplicate days");
        for (d, h) in &all {
            assert!((COVERED_YEARS.0..=COVERED_YEARS.1).contains(&d.year()));
            assert!(["rest_day", "eve", "chol_hamoed", "observance"].contains(&h.kind));
        }
        // Nine statutory rest days a year: Rosh Hashana x2, Yom Kippur, Sukkot,
        // Shemini Atzeret, Pesach, seventh of Pesach, Shavuot, Independence Day.
        for year in [2026, 2027] {
            let n = all
                .iter()
                .filter(|(d, h)| d.year() == year && h.kind == "rest_day")
                .count();
            assert_eq!(n, 9, "{year}");
        }
    }
}

#[cfg(test)]
mod rest_block_tests {
    use super::rest_blocks;
    use shift_rules::Date;

    fn d(s: &str) -> Date {
        s.parse().expect("date")
    }

    #[test]
    fn blocks_follow_the_owner_rules() {
        let blocks = rest_blocks();
        let has = |first: &str, last: &str| {
            blocks
                .iter()
                .any(|b| b.first == d(first) && b.last == d(last))
        };
        assert!(has("2026-09-12", "2026-09-13"), "Rosh Hashana: two days");
        assert!(
            has("2026-04-02", "2026-04-03"),
            "Pesach: two days like Rosh Hashana"
        );
        assert!(has("2026-05-22", "2026-05-22"), "Shavuot: one day");
        assert!(
            has("2026-09-21", "2026-09-21"),
            "Yom Kippur: an ordinary holiday"
        );
        // Chanukah (2026-12-05..12) is never rest.
        assert!(
            !blocks
                .iter()
                .any(|b| b.first <= d("2026-12-12") && b.last >= d("2026-12-05"))
        );
    }
}
