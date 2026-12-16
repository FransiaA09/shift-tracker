//! The owner's workplace contract, as stated by the owner on 2026-12-16:
//! - weekday: after 8 h in a shift, 2 h at 125 %, then 150 %;
//! - weekend window Friday 16:00 to Sunday 04:00: 150 %; overtime inside it
//!   175 % for the first 2 overtime hours, then 200 %;
//! - weekly limit 42 h counting every worked hour; past it every hour is
//!   overtime, the tiers restarting each work day (125 % first, or 175 % in
//!   the weekend window);
//! - a shift belongs to the week of the date it starts on (a Saturday night
//!   shift that runs into Sunday stays in the old week).
#![deny(clippy::float_arithmetic)]

use jiff::civil::{Date, date};
use jiff::tz::TimeZone;
use shift_rules::{
    Agorot, Bucket, BucketKind, Minutes, OvertimeTier, PayOverrides, RateBp, RateChange,
    RestWindow, ScheduleType, ShiftInput, WeekTime, WeekType, Weekday, Workday, WorkplaceRules,
    compute_workdays, params_2026,
};

const TZ: &str = "Asia/Jerusalem";

// Week of Sunday 2026-01-04 .. Saturday 2026-01-10; next Sunday 2026-01-11.
const SUN: Date = date(2026, 1, 4);
const MON: Date = date(2026, 1, 5);
const TUE: Date = date(2026, 1, 6);
const WED: Date = date(2026, 1, 7);
const THU: Date = date(2026, 1, 8);
const FRI: Date = date(2026, 1, 9);
const SAT: Date = date(2026, 1, 10);
const NEXT_SUN: Date = date(2026, 1, 11);

fn tier(after_hours: i64, rate: u32) -> OvertimeTier {
    OvertimeTier {
        after_overtime_minutes: after_hours * 60,
        rate_bp: RateBp(rate),
    }
}

/// The owner's contract. In the app these values are entered per workplace;
/// here they are test data, not rates of the engine.
fn owner_workplace() -> WorkplaceRules {
    let mut w = WorkplaceRules::new(1, ScheduleType::ShiftBased, WeekType::SixDay);
    w.rest_window = Some(RestWindow {
        start: WeekTime {
            weekday: Weekday::Friday,
            minute_of_day: 16 * 60,
        },
        end: WeekTime {
            weekday: Weekday::Sunday,
            minute_of_day: 4 * 60,
        },
    });
    w.overrides = PayOverrides {
        daily_standard_minutes: Some(480),
        daily_standard_before_rest_minutes: Some(480),
        weekly_standard_minutes: Some(42 * 60),
        overtime_tiers: Some(vec![tier(0, 12_500), tier(2, 15_000)]),
        rest_day_rate_bp: Some(RateBp(15_000)),
        rest_overtime_tiers: Some(vec![tier(0, 17_500), tier(2, 20_000)]),
        weekly_counts_all_hours: true,
        ..PayOverrides::default()
    };
    w.rates.push(RateChange {
        effective_from: date(2020, 1, 1),
        hourly_rate: Agorot(6_000),
    });
    w
}

fn at(d: Date, hour: i8) -> i64 {
    let tz: TimeZone = jiff::tz::db().get(TZ).expect("zone");
    tz.to_timestamp(d.at(hour, 0, 0, 0))
        .expect("local")
        .as_second()
}

/// A shift from `hour` on `d` lasting `hours`.
fn shift(d: Date, hour: i8, hours: i64) -> ShiftInput {
    let start = at(d, hour);
    ShiftInput {
        workplace_id: 1,
        start_utc: start,
        end_utc: start + hours * 3600,
        break_minutes: 0,
        pay_adjustment_bp: 0,
    }
}

fn run(shifts: &[ShiftInput]) -> Vec<Workday> {
    compute_workdays(
        &params_2026().expect("params"),
        TZ,
        &[owner_workplace()],
        shifts,
    )
    .expect("workdays")
    .days
}

fn b(kind: BucketKind, rate: u32, hours_x60: i64) -> Bucket {
    Bucket {
        kind,
        rate_bp: RateBp(rate),
        minutes: Minutes(hours_x60),
    }
}
fn reg(m: i64) -> Bucket {
    b(BucketKind::Regular, 10_000, m)
}
fn ot(rate: u32, m: i64) -> Bucket {
    b(BucketKind::Overtime, rate, m)
}
fn rest(m: i64) -> Bucket {
    b(BucketKind::RestDay, 15_000, m)
}
fn rest_ot(rate: u32, m: i64) -> Bucket {
    b(BucketKind::RestDayOvertime, rate, m)
}

#[test]
fn weekday_twelve_hours() {
    let d = run(&[shift(WED, 8, 12)]);
    assert_eq!(
        d[0].buckets,
        vec![reg(480), ot(12_500, 120), ot(15_000, 120)]
    );
}

#[test]
fn friday_from_15_weekend_starts_at_16() {
    // "if the shift started at 15:00 the first hour is 100 %, the second 150 %".
    let d = run(&[shift(FRI, 15, 3)]);
    assert_eq!(d[0].buckets, vec![reg(60), rest(120)]);
}

#[test]
fn friday_from_7_overtime_meets_weekend() {
    // 9th hour 15:00-16:00 at 125 %; 10th 16:00-17:00 at 175 %; then 200 %.
    let d = run(&[shift(FRI, 7, 12)]);
    assert_eq!(
        d[0].buckets,
        vec![
            reg(480),
            ot(12_500, 60),
            rest_ot(17_500, 60),
            rest_ot(20_000, 120)
        ]
    );
    // 12 h at 60 ILS: 8×60 + 75 + 105 + 2×120 = 900 ILS.
    assert_eq!(d[0].gross_agorot, Agorot(90_000));
}

#[test]
fn weekly_limit_counts_every_hour() {
    let d = run(&[
        shift(SUN, 8, 12),
        shift(MON, 8, 12),
        shift(TUE, 8, 12),
        shift(WED, 8, 8),  // 36 h before: 6 h regular, then overtime
        shift(THU, 8, 4),  // past 42 h: overtime from the first hour, 125 % then 150 %
        shift(FRI, 20, 3), // past 42 h, in the weekend: 175 % then 200 %
    ]);
    let full_day = vec![reg(480), ot(12_500, 120), ot(15_000, 120)];
    assert_eq!(d[0].buckets, full_day);
    assert_eq!(d[1].buckets, full_day);
    assert_eq!(d[2].buckets, full_day);
    assert_eq!(d[3].buckets, vec![reg(360), ot(12_500, 120)]);
    assert_eq!(d[4].buckets, vec![ot(12_500, 120), ot(15_000, 120)]);
    assert_eq!(
        d[5].buckets,
        vec![rest_ot(17_500, 120), rest_ot(20_000, 60)]
    );
}

#[test]
fn saturday_night_shift_stays_in_its_week() {
    let d = run(&[
        shift(SUN, 8, 12),
        shift(MON, 8, 12),
        shift(TUE, 8, 12),
        shift(WED, 8, 8),
        shift(SAT, 22, 8),     // 22:00-06:00: past 42 h, weekend until 04:00
        shift(NEXT_SUN, 8, 8), // new week: limit counted from zero
    ]);
    let sat = &d[4];
    assert_eq!(sat.date, SAT);
    assert_eq!(sat.week_start, SUN);
    assert_eq!(
        sat.buckets,
        vec![ot(15_000, 120), rest_ot(17_500, 120), rest_ot(20_000, 240)]
    );
    assert_eq!(d[5].week_start, NEXT_SUN);
    assert_eq!(d[5].buckets, vec![reg(480)]);
}

#[test]
fn contract_tiers_need_no_unverified_flag() {
    let out = compute_workdays(
        &params_2026().expect("params"),
        TZ,
        &[owner_workplace()],
        &[shift(FRI, 7, 12)],
    )
    .expect("workdays");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
}

#[test]
fn night_overtime_threshold_is_per_workplace() {
    // 22:00-06:00 on a weekday: a night work day.
    let night = |standard: Option<i64>| {
        let mut w = owner_workplace();
        w.rest_window = None;
        w.overrides.night_day_standard_minutes = standard;
        compute_workdays(
            &params_2026().expect("params"),
            TZ,
            &[w],
            &[shift(TUE, 22, 9)],
        )
        .expect("workdays")
        .days[0]
            .buckets
            .clone()
    };
    // Law: 7 h regular.
    assert_eq!(night(None), vec![reg(420), ot(12_500, 120)]);
    // Contract: 8 h regular before overtime.
    assert_eq!(night(Some(480)), vec![reg(480), ot(12_500, 60)]);
}

/// Rosh Hashana 2026: Saturday 12 and Sunday 13 September, eve on Friday 11.
fn with_rosh_hashana() -> WorkplaceRules {
    let mut w = owner_workplace();
    w.holidays.push(shift_rules::HolidayBlock {
        first: date(2026, 9, 12),
        last: date(2026, 9, 13),
    });
    w
}

fn days_of(w: WorkplaceRules, shifts: &[ShiftInput]) -> Vec<Workday> {
    compute_workdays(&params_2026().expect("params"), TZ, &[w], shifts)
        .expect("workdays")
        .days
}

#[test]
fn holiday_on_a_weekend_runs_to_monday_4am() {
    // Owner: eve on Friday -> 16:00 as usual, ends Monday 04:00.
    let sunday = days_of(with_rosh_hashana(), &[shift(date(2026, 9, 13), 8, 8)]);
    assert_eq!(
        sunday[0].buckets,
        vec![rest(480)],
        "Sunday is holiday: 150 %"
    );
    let monday = days_of(with_rosh_hashana(), &[shift(date(2026, 9, 14), 2, 4)]);
    assert_eq!(
        monday[0].buckets,
        vec![reg(120), rest(120)],
        "rest ends 04:00"
    );
    // Without the holiday the same Sunday is an ordinary day.
    let plain = days_of(owner_workplace(), &[shift(date(2026, 9, 13), 8, 8)]);
    assert_eq!(plain[0].buckets, vec![reg(480)]);
}

#[test]
fn holiday_overlapping_shabbat_is_still_150() {
    // Saturday inside both the weekly rest and Rosh Hashana: no double premium.
    let sat = days_of(with_rosh_hashana(), &[shift(date(2026, 9, 12), 8, 8)]);
    assert_eq!(sat[0].buckets, vec![rest(480)]);
}

#[test]
fn weekday_holiday_eve_starts_at_16() {
    // Shavuot 2026 is Friday 22 May; its eve Thursday 21 May from 16:00.
    let mut w = owner_workplace();
    w.holidays.push(shift_rules::HolidayBlock {
        first: date(2026, 5, 22),
        last: date(2026, 5, 22),
    });
    let thu = days_of(w, &[shift(date(2026, 5, 21), 15, 3)]);
    assert_eq!(thu[0].buckets, vec![reg(60), rest(120)]);
}
