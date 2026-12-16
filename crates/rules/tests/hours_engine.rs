//! Hours engine and gross totals: thresholds, clock changes, overrides,
//! errors (table-driven), and properties (proptest).
#![deny(clippy::float_arithmetic)]

use jiff::civil::{Date, date};
use jiff::tz::TimeZone;
use proptest::prelude::*;
use shift_rules::{
    Agorot, Bucket, BucketKind, Minutes, OvertimeTier, ParamsFile, RateBp, RateChange, RestWindow,
    RulesError, ScheduleType, ShiftInput, ShiftProblem, TotalsRequest, Warning, WeekTime, WeekType,
    Weekday, Workday, WorkplaceRules, compute_totals, compute_workdays, minimum_hourly_wage,
    params_2026, shift_query_range, split_at_local_midnight,
};

const TZ: &str = "Asia/Jerusalem";

fn params() -> ParamsFile {
    params_2026().expect("params")
}

fn tz() -> TimeZone {
    jiff::tz::db().get(TZ).expect("zone")
}

/// Unix seconds of a local wall-clock time (compatible disambiguation).
fn at(d: Date, hour: i8, minute: i8) -> i64 {
    tz().to_timestamp(d.at(hour, minute, 0, 0))
        .expect("local time")
        .as_second()
}

/// 60 ILS/h = 100 agorot per minute: gross = Σ minutes × `rate_bp` / 100.
fn wp(id: i64, week: WeekType) -> WorkplaceRules {
    let schedule = match week {
        WeekType::FiveDay => ScheduleType::DayFiveDay,
        WeekType::SixDay => ScheduleType::ShiftBased,
    };
    let mut w = WorkplaceRules::new(id, schedule, week);
    w.rates.push(RateChange {
        effective_from: date(2020, 1, 1),
        hourly_rate: Agorot(6_000),
    });
    w
}

fn shift(id: i64, start: i64, end: i64, break_minutes: i64) -> ShiftInput {
    ShiftInput {
        workplace_id: id,
        start_utc: start,
        end_utc: end,
        break_minutes,
        pay_adjustment_bp: 0,
    }
}

fn days(workplaces: &[WorkplaceRules], shifts: &[ShiftInput]) -> Vec<Workday> {
    compute_workdays(&params(), TZ, workplaces, shifts)
        .expect("workdays")
        .days
}

fn bucket(kind: BucketKind, rate: u32, minutes: i64) -> Bucket {
    Bucket {
        kind,
        rate_bp: RateBp(rate),
        minutes: Minutes(minutes),
    }
}

fn reg(m: i64) -> Bucket {
    bucket(BucketKind::Regular, 10_000, m)
}
fn ot(rate: u32, m: i64) -> Bucket {
    bucket(BucketKind::Overtime, rate, m)
}

// 2026-01-04 is a Sunday; 2026-01-09 a Friday; 2026-01-10 a Saturday.
const SUN: Date = date(2026, 1, 4);
const WED: Date = date(2026, 1, 7);
const THU: Date = date(2026, 1, 8);
const FRI: Date = date(2026, 1, 9);
const SAT: Date = date(2026, 1, 10);

/// One shift starting at 08:00 for `minutes`, on `d`.
fn one_day(
    week: WeekType,
    d: Date,
    minutes: i64,
    configure: impl Fn(&mut WorkplaceRules),
) -> Vec<Bucket> {
    let mut w = wp(1, week);
    configure(&mut w);
    let start = at(d, 8, 0);
    let out = days(&[w], &[shift(1, start, start + minutes * 60, 0)]);
    assert_eq!(out.len(), 1);
    out[0].buckets.clone()
}

#[test]
fn daily_thresholds_table() {
    let none = |_: &mut WorkplaceRules| {};
    let short_thursday = |w: &mut WorkplaceRules| w.five_day_short_day = Some(Weekday::Thursday);
    let table: Vec<(WeekType, Date, i64, Vec<Bucket>)> = vec![
        // Six-day week, regular day standard 480.
        (WeekType::SixDay, WED, 479, vec![reg(479)]),
        (WeekType::SixDay, WED, 480, vec![reg(480)]),
        (WeekType::SixDay, WED, 481, vec![reg(480), ot(12_500, 1)]),
        (WeekType::SixDay, WED, 600, vec![reg(480), ot(12_500, 120)]),
        (
            WeekType::SixDay,
            WED,
            601,
            vec![reg(480), ot(12_500, 120), ot(15_000, 1)],
        ),
        // Six-day week, Friday = day before the weekly rest: 420.
        (WeekType::SixDay, FRI, 420, vec![reg(420)]),
        (WeekType::SixDay, FRI, 421, vec![reg(420), ot(12_500, 1)]),
        // Five-day week, regular day 516.
        (WeekType::FiveDay, WED, 516, vec![reg(516)]),
        (WeekType::FiveDay, WED, 517, vec![reg(516), ot(12_500, 1)]),
        (WeekType::FiveDay, THU, 517, vec![reg(516), ot(12_500, 1)]),
    ];
    for (week, d, minutes, expected) in table {
        assert_eq!(
            one_day(week, d, minutes, none),
            expected,
            "{week:?} {d} {minutes}"
        );
    }
    // Five-day week with a fixed short Thursday: 456.
    assert_eq!(
        one_day(WeekType::FiveDay, THU, 456, short_thursday),
        vec![reg(456)]
    );
    assert_eq!(
        one_day(WeekType::FiveDay, THU, 457, short_thursday),
        vec![reg(456), ot(12_500, 1)]
    );
}

#[test]
fn night_work_threshold_is_120_minutes_in_window() {
    // Ends at 22:00 + n minutes; starts so the shift is 481 minutes long.
    let run = |night_minutes: i64| {
        let end = at(WED, 22, 0) + night_minutes * 60;
        let start = end - 481 * 60;
        let out = days(&[wp(1, WeekType::SixDay)], &[shift(1, start, end, 0)]);
        (out[0].night_work, out[0].buckets.clone())
    };
    assert_eq!(run(119), (false, vec![reg(480), ot(12_500, 1)]));
    assert_eq!(run(120), (true, vec![reg(420), ot(12_500, 61)]));
}

#[test]
fn weekly_standard_edge() {
    // Six-day week: Sun-Thu 480 each (2400), Friday: 120 left of 2520.
    let w = wp(1, WeekType::SixDay);
    let mut shifts: Vec<ShiftInput> = (0..5)
        .map(|i| {
            let d = SUN.checked_add(jiff::Span::new().days(i)).expect("date");
            shift(1, at(d, 8, 0), at(d, 16, 0), 0)
        })
        .collect();
    shifts.push(shift(1, at(FRI, 8, 0), at(FRI, 10, 0), 0));
    let out = days(std::slice::from_ref(&w), &shifts);
    assert_eq!(out[5].buckets, vec![reg(120)], "exactly 2520 in the week");
    shifts[5].end_utc += 60;
    let out = days(&[w], &shifts);
    assert_eq!(
        out[5].buckets,
        vec![reg(120), ot(12_500, 1)],
        "2521st minute is overtime"
    );
}

#[test]
fn night_day_is_not_offset_against_the_week() {
    // Week already at 2520 regular; a Friday night shift keeps its 420
    // regular minutes (per-day counting for night work).
    let w = wp(1, WeekType::SixDay);
    let mut shifts: Vec<ShiftInput> = (0..5)
        .map(|i| {
            let d = SUN.checked_add(jiff::Span::new().days(i)).expect("date");
            shift(1, at(d, 7, 0), at(d, 15, 24), 0) // 504 min
        })
        .collect();
    shifts.push(shift(1, at(FRI, 22, 0), at(SAT, 6, 0), 0));
    let out = days(&[w], &shifts);
    let friday = &out[5];
    assert!(friday.night_work);
    assert_eq!(friday.date, FRI);
    // Friday 22:00-24:00 regular; Saturday 00:00-06:00 is in the default
    // rest window (whole Saturday): 300 within the 420 standard, the last 60
    // are overtime during the rest.
    assert_eq!(
        friday.buckets,
        vec![
            reg(120),
            bucket(BucketKind::RestDay, 15_000, 300),
            bucket(BucketKind::RestDayOvertime, 15_000, 60)
        ]
    );
}

#[test]
fn break_is_removed_from_the_end_and_seconds_are_floored() {
    let w = wp(1, WeekType::SixDay);
    let out = days(
        std::slice::from_ref(&w),
        &[shift(1, at(WED, 8, 0), at(WED, 17, 0), 60)],
    );
    assert_eq!(out[0].worked_minutes, Minutes(480));
    assert_eq!(out[0].buckets, vec![reg(480)]);
    // 08:00:59 -> 09:00:30 floors to 08:00 -> 09:00.
    let out = days(&[w], &[shift(1, at(WED, 8, 0) + 59, at(WED, 9, 0) + 30, 0)]);
    assert_eq!(out[0].worked_minutes, Minutes(60));
}

#[test]
fn two_shifts_on_one_date_form_one_work_day() {
    let w = wp(1, WeekType::SixDay);
    let out = days(
        &[w],
        &[
            shift(1, at(WED, 14, 0), at(WED, 18, 0), 0),
            shift(1, at(WED, 6, 0), at(WED, 11, 0), 0),
        ],
    );
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].buckets, vec![reg(480), ot(12_500, 60)]);
}

#[test]
fn overrides_and_rest_window() {
    let mut w = wp(1, WeekType::SixDay);
    w.overrides.daily_standard_minutes = Some(450);
    w.overrides.overtime_tiers = Some(vec![
        OvertimeTier {
            after_overtime_minutes: 0,
            rate_bp: RateBp(13_000),
        },
        OvertimeTier {
            after_overtime_minutes: 60,
            rate_bp: RateBp(16_000),
        },
    ]);
    let out = days(
        std::slice::from_ref(&w),
        &[shift(1, at(WED, 8, 0), at(WED, 17, 0), 0)],
    );
    assert_eq!(
        out[0].buckets,
        vec![reg(450), ot(13_000, 60), ot(16_000, 30)]
    );

    // Rest window Friday 16:00 -> Saturday 20:00; Friday 12:00-19:00.
    let mut w = wp(1, WeekType::SixDay);
    w.rest_window = Some(RestWindow {
        start: WeekTime {
            weekday: Weekday::Friday,
            minute_of_day: 16 * 60,
        },
        end: WeekTime {
            weekday: Weekday::Saturday,
            minute_of_day: 20 * 60,
        },
    });
    let out = days(
        std::slice::from_ref(&w),
        &[shift(1, at(FRI, 12, 0), at(FRI, 19, 0), 0)],
    );
    assert_eq!(
        out[0].buckets,
        vec![reg(240), bucket(BucketKind::RestDay, 15_000, 180)]
    );
    // Saturday 18:00-22:00: 120 rest, then 120 ordinary.
    let out = days(&[w], &[shift(1, at(SAT, 18, 0), at(SAT, 22, 0), 0)]);
    assert_eq!(
        out[0].buckets,
        vec![reg(120), bucket(BucketKind::RestDay, 15_000, 120)]
    );
}

#[test]
fn night_premium_is_added_to_night_minutes_only() {
    let mut w = wp(1, WeekType::SixDay);
    w.overrides.night_premium_bp = Some(RateBp(2_500));
    let out = days(&[w], &[shift(1, at(WED, 20, 0), at(WED, 23, 0), 0)]);
    assert_eq!(
        out[0].buckets,
        vec![reg(120), bucket(BucketKind::Regular, 12_500, 60)]
    );
}

#[test]
fn rest_day_overtime_is_flagged_unverified() {
    let w = wp(1, WeekType::SixDay);
    let report = compute_workdays(
        &params(),
        TZ,
        &[w],
        &[shift(1, at(SAT, 8, 0), at(SAT, 18, 0), 0)],
    )
    .expect("report");
    assert_eq!(
        report.days[0].buckets,
        vec![
            bucket(BucketKind::RestDay, 15_000, 480),
            bucket(BucketKind::RestDayOvertime, 15_000, 120)
        ]
    );
    assert!(
        report
            .unverified_params
            .contains(&"hours_of_work.weekly_rest_overtime_rates".to_owned())
    );
    assert!(
        report
            .warnings
            .contains(&Warning::RestDayOvertimeRateUnverified {
                workplace_id: 1,
                date: SAT
            })
    );
}

#[test]
fn legal_limit_and_missing_rate_warnings() {
    let mut w = wp(1, WeekType::SixDay);
    w.rates.clear();
    let report = compute_workdays(
        &params(),
        TZ,
        &[w],
        &[shift(1, at(WED, 6, 0), at(WED, 18, 1), 0)],
    )
    .expect("report");
    assert_eq!(report.days[0].gross_agorot, Agorot(0));
    assert!(report.warnings.contains(&Warning::MissingRate {
        workplace_id: 1,
        date: WED
    }));
    assert!(report.warnings.contains(&Warning::DayOverLegalMaximum {
        workplace_id: 1,
        date: WED,
        minutes: 721
    }));
}

#[test]
fn input_errors() {
    let p = params();
    let w = wp(1, WeekType::SixDay);
    let s = at(WED, 8, 0);
    let cases: Vec<(ShiftInput, RulesError)> = vec![
        (
            shift(1, s, s, 0),
            RulesError::InvalidShift {
                index: 0,
                problem: ShiftProblem::EndNotAfterStart,
            },
        ),
        (
            shift(1, s, s + 600, 11),
            RulesError::InvalidShift {
                index: 0,
                problem: ShiftProblem::BreakLongerThanShift,
            },
        ),
        (
            shift(1, s, s + 600, -1),
            RulesError::InvalidShift {
                index: 0,
                problem: ShiftProblem::NegativeBreak,
            },
        ),
        (
            ShiftInput {
                pay_adjustment_bp: -10_001,
                ..shift(1, s, s + 600, 0)
            },
            RulesError::InvalidShift {
                index: 0,
                problem: ShiftProblem::AdjustmentBelowMinus100,
            },
        ),
        (
            shift(1, s, s + 8 * 24 * 3600, 0),
            RulesError::InvalidShift {
                index: 0,
                problem: ShiftProblem::TooLong,
            },
        ),
        (
            shift(9, s, s + 600, 0),
            RulesError::UnknownWorkplace {
                index: 0,
                workplace_id: 9,
            },
        ),
    ];
    for (input, expected) in cases {
        assert_eq!(
            compute_workdays(&p, TZ, std::slice::from_ref(&w), &[input]).err(),
            Some(expected)
        );
    }
    assert_eq!(
        compute_workdays(&p, "Mars/Olympus", std::slice::from_ref(&w), &[]).err(),
        Some(RulesError::UnknownTimeZone("Mars/Olympus".to_owned()))
    );
    let bad = WorkplaceRules::new(2, ScheduleType::DayFiveDay, WeekType::SixDay);
    assert!(matches!(
        compute_workdays(&p, TZ, &[bad], &[]),
        Err(RulesError::InvalidWorkplace {
            workplace_id: 2,
            ..
        })
    ));
    assert_eq!(
        compute_workdays(&p, TZ, &[w.clone(), w.clone()], &[]).err(),
        Some(RulesError::DuplicateWorkplace(1))
    );
    let request = TotalsRequest {
        time_zone: TZ,
        from: THU,
        to: WED,
        workplaces: &[],
        shifts: &[],
    };
    assert_eq!(
        compute_totals(&p, &request).err(),
        Some(RulesError::InvalidPeriod)
    );
}

// --- Clock changes (dates from the tz database bundled in jiff) ---

#[test]
fn tz_database_has_the_2025_and_2026_israeli_clock_changes() {
    let tz = tz();
    let offset = |utc: &str| {
        tz.to_offset(utc.parse::<jiff::Timestamp>().expect("instant"))
            .seconds()
            / 3600
    };
    // Summer time starts on the Friday before the last Sunday of March at 02:00.
    assert_eq!(offset("2026-03-26T23:59:59Z"), 2);
    assert_eq!(offset("2026-03-27T00:00:00Z"), 3);
    assert_eq!(offset("2025-03-27T23:59:59Z"), 2);
    assert_eq!(offset("2025-03-28T00:00:00Z"), 3);
    // Ends on the last Sunday of October at 02:00 (back to 01:00).
    assert_eq!(offset("2026-10-24T22:59:59Z"), 3);
    assert_eq!(offset("2026-10-24T23:00:00Z"), 2);
    assert_eq!(offset("2025-10-25T22:59:59Z"), 3);
    assert_eq!(offset("2025-10-25T23:00:00Z"), 2);
}

#[test]
fn local_days_on_clock_change_dates_have_23_and_25_hours() {
    let spring = date(2026, 3, 27);
    let autumn = date(2026, 10, 25);
    let next = |d: Date| d.tomorrow().expect("date");
    let split =
        |d: Date| split_at_local_midnight(TZ, at(d, 0, 0), at(next(d), 0, 0)).expect("split");
    assert_eq!(split(spring)[0].minutes, Minutes(23 * 60));
    assert_eq!(split(autumn)[0].minutes, Minutes(25 * 60));

    // A day shift 00:00-08:00 local is 7 real hours in spring, 9 in autumn.
    let w = wp(1, WeekType::SixDay);
    let worked = |d: Date| {
        days(
            std::slice::from_ref(&w),
            &[shift(1, at(d, 0, 0), at(d, 8, 0), 0)],
        )[0]
        .worked_minutes
    };
    assert_eq!(worked(spring), Minutes(420));
    assert_eq!(worked(autumn), Minutes(540));
}

#[test]
fn query_range_and_minimum_wage() {
    let (from, to) = shift_query_range(TZ, date(2026, 4, 1), date(2026, 4, 30)).expect("range");
    assert_eq!(from, at(date(2026, 3, 25), 0, 0));
    assert_eq!(to, at(date(2026, 5, 1), 0, 0));
    let p = params();
    assert_eq!(
        minimum_hourly_wage(&p, date(2026, 3, 31)),
        Ok(Agorot(3_432))
    );
    assert_eq!(minimum_hourly_wage(&p, date(2026, 4, 1)), Ok(Agorot(3_540)));
}

// --- Properties ---

fn sum_buckets(b: &[Bucket]) -> i64 {
    b.iter().map(|b| b.minutes.0).sum()
}

prop_compose! {
    /// Any shift in 2026, up to 15 hours, any start minute.
    fn any_shift()(day in 0i64..365, start_min in 0i64..1440, len in 1i64..=900, brk in 0i64..=60)
        -> (i64, i64, i64) {
        let base = at(date(2026, 1, 1), 0, 0);
        let start = base + (day * 1440 + start_min) * 60;
        (start, start + len * 60, brk.min(len))
    }
}

prop_compose! {
    /// A day shift: starts 07:00-11:59 local, at most 10 h, so it never
    /// touches the night window (22:00-06:00) nor reaches midnight.
    fn day_shift()(day in 0i64..60, start_min in 420i64..720, len in 1i64..=600)
        -> (i64, i64) {
        let d = date(2026, 1, 4).checked_add(jiff::Span::new().days(day)).expect("date");
        let start = at(d, 0, 0) + start_min * 60;
        (start, start + len * 60)
    }
}

fn week_of(six: bool) -> WeekType {
    if six {
        WeekType::SixDay
    } else {
        WeekType::FiveDay
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    /// Tier minutes sum to worked minutes; worked = floored length - break;
    /// gross is never negative.
    #[test]
    fn tiers_sum_to_shift_minutes(shifts in prop::collection::vec(any_shift(), 1..12), six in any::<bool>()) {
        let w = wp(1, week_of(six));
        let input: Vec<ShiftInput> = shifts.iter().map(|&(s, e, b)| shift(1, s, e, b)).collect();
        let out = days(&[w], &input);
        let mut total = 0;
        for d in &out {
            prop_assert_eq!(sum_buckets(&d.buckets), d.worked_minutes.0);
            prop_assert!(d.gross_agorot.0 >= 0);
            total += d.worked_minutes.0;
        }
        let expected: i64 = shifts.iter().map(|&(s, e, b)| (e - s) / 60 - b).sum();
        prop_assert_eq!(total, expected);
    }

    /// Splitting at local midnights preserves the minutes.
    #[test]
    fn midnight_split_preserves_minutes((s, e, _) in any_shift()) {
        let parts = split_at_local_midnight(TZ, s, e).expect("split");
        let sum: i64 = parts.iter().map(|p| p.minutes.0).sum();
        prop_assert_eq!(sum, (e - s) / 60);
        prop_assert!(parts.len() <= 2);
    }

    /// A higher hourly rate never lowers gross.
    #[test]
    fn gross_never_falls_as_rate_rises(
        shifts in prop::collection::vec(any_shift(), 1..8),
        rate in 1i64..20_000,
        raise in 0i64..5_000,
    ) {
        let input: Vec<ShiftInput> = shifts.iter().map(|&(s, e, b)| shift(1, s, e, b)).collect();
        let gross = |r: i64| {
            let mut w = wp(1, WeekType::SixDay);
            w.rates = vec![RateChange { effective_from: date(2020, 1, 1), hourly_rate: Agorot(r) }];
            let t = compute_totals(&params(), &TotalsRequest {
                time_zone: TZ, from: date(2026, 1, 1), to: date(2026, 12, 31),
                workplaces: &[w], shifts: &input,
            }).expect("totals");
            t.combined.gross_agorot.0
        };
        prop_assert!(gross(rate + raise) >= gross(rate));
    }

    /// Adding a day shift never lowers gross; weekly regular minutes never
    /// exceed the 42-hour standard (day shifts only).
    #[test]
    fn more_work_never_pays_less(
        shifts in prop::collection::vec(day_shift(), 0..14),
        extra in day_shift(),
        six in any::<bool>(),
    ) {
        let w = wp(1, week_of(six));
        let input: Vec<ShiftInput> = shifts.iter().map(|&(s, e)| shift(1, s, e, 0)).collect();
        let mut more = input.clone();
        more.push(shift(1, extra.0, extra.1, 0));
        let total = |v: &[ShiftInput]| -> i64 {
            days(std::slice::from_ref(&w), v).iter().map(|d| d.gross_agorot.0).sum()
        };
        prop_assert!(total(&more) >= total(&input));

        let mut weekly: std::collections::BTreeMap<Date, i64> = std::collections::BTreeMap::new();
        for d in days(std::slice::from_ref(&w), &more) {
            let regular: i64 = d.buckets.iter()
                .filter(|b| b.kind == BucketKind::Regular)
                .map(|b| b.minutes.0)
                .sum();
            *weekly.entry(d.week_start).or_default() += regular;
        }
        for (week, minutes) in weekly {
            prop_assert!(minutes <= 2_520, "week {} has {} regular minutes", week, minutes);
        }
    }

    /// Week and workplace totals are exact sums of the work days.
    #[test]
    fn totals_add_up(shifts in prop::collection::vec(any_shift(), 0..12)) {
        let w = wp(1, WeekType::SixDay);
        let input: Vec<ShiftInput> = shifts.iter().map(|&(s, e, b)| shift(1, s, e, b)).collect();
        let t = compute_totals(&params(), &TotalsRequest {
            time_zone: TZ, from: date(2026, 1, 1), to: date(2026, 12, 31),
            workplaces: &[w], shifts: &input,
        }).expect("totals");
        let wt = &t.workplaces[0];
        let day_sum: i64 = wt.days.iter().map(|d| d.gross_agorot.0).sum();
        let week_sum: i64 = wt.weeks.iter().map(|w| w.gross_agorot.0).sum();
        prop_assert_eq!(day_sum, wt.gross_agorot.0);
        prop_assert_eq!(week_sum, wt.gross_agorot.0);
        prop_assert_eq!(sum_buckets(&wt.buckets), wt.worked_minutes.0);
        prop_assert_eq!(t.combined.gross_agorot, wt.gross_agorot);
    }
}
