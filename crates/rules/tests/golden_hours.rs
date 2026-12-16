//! Golden cases from `tests/golden/hours/` (hand-calculated; see each
//! file's `working`). Compares the engine's totals with the expected subset.
#![deny(clippy::float_arithmetic)]

use jiff::Timestamp;
use serde_json::{Value, json};
use shift_rules::{
    Date, RateChange, ScheduleType, ShiftInput, Sign, TotalsRequest, WeekType, WorkplaceRules,
    compute_totals, params_2026, parse_shekels,
};

const CASES: &[(&str, &str)] = &[
    (
        "six_day_week",
        include_str!("../../../tests/golden/hours/six_day_week.json"),
    ),
    (
        "five_day_week_kz_example",
        include_str!("../../../tests/golden/hours/five_day_week_kz_example.json"),
    ),
    (
        "night_shifts_midnight",
        include_str!("../../../tests/golden/hours/night_shifts_midnight.json"),
    ),
    (
        "clock_change_spring_2026",
        include_str!("../../../tests/golden/hours/clock_change_spring_2026.json"),
    ),
    (
        "clock_change_autumn_2026",
        include_str!("../../../tests/golden/hours/clock_change_autumn_2026.json"),
    ),
    (
        "rate_change_and_rounding",
        include_str!("../../../tests/golden/hours/rate_change_and_rounding.json"),
    ),
    (
        "month_boundary_two_workplaces",
        include_str!("../../../tests/golden/hours/month_boundary_two_workplaces.json"),
    ),
];

fn date(v: &Value) -> Date {
    v.as_str().expect("date string").parse().expect("ISO date")
}

fn instant(v: &Value) -> i64 {
    v.as_str()
        .expect("instant string")
        .parse::<Timestamp>()
        .expect("RFC 3339 instant with offset")
        .as_second()
}

fn workplace(v: &Value) -> WorkplaceRules {
    let schedule = match v["schedule_type"].as_str() {
        Some("shift_based") => ScheduleType::ShiftBased,
        Some("day_five_day") => ScheduleType::DayFiveDay,
        other => panic!("schedule_type {other:?}"),
    };
    let week = match v["week_type"].as_str() {
        Some("five_day") => WeekType::FiveDay,
        Some("six_day") => WeekType::SixDay,
        other => panic!("week_type {other:?}"),
    };
    let mut wp = WorkplaceRules::new(v["id"].as_i64().expect("id"), schedule, week);
    for r in v["rates"].as_array().expect("rates") {
        wp.rates.push(RateChange {
            effective_from: date(&r["from"]),
            hourly_rate: parse_shekels(r["hourly_ils"].as_str().expect("rate"), Sign::NonNegative)
                .expect("shekels"),
        });
    }
    wp
}

fn shift(v: &Value) -> ShiftInput {
    ShiftInput {
        workplace_id: v["workplace_id"].as_i64().expect("workplace_id"),
        start_utc: instant(&v["start"]),
        end_utc: instant(&v["end"]),
        break_minutes: v["break_minutes"].as_i64().unwrap_or(0),
        pay_adjustment_bp: v["pay_adjustment_bp"]
            .as_i64()
            .map_or(0, |a| i32::try_from(a).expect("adjustment")),
    }
}

/// Every key of `expected` must equal the same key of `actual` (recursively
/// for objects; arrays compare element-wise with the same rule).
fn assert_subset(case: &str, path: &str, expected: &Value, actual: &Value) {
    match (expected, actual) {
        (Value::Object(e), Value::Object(a)) => {
            for (k, ev) in e {
                let av = a.get(k).unwrap_or(&Value::Null);
                assert_subset(case, &format!("{path}.{k}"), ev, av);
            }
        }
        (Value::Array(e), Value::Array(a)) => {
            assert_eq!(e.len(), a.len(), "{case}{path}: length, actual {actual}");
            for (i, (ev, av)) in e.iter().zip(a).enumerate() {
                assert_subset(case, &format!("{path}[{i}]"), ev, av);
            }
        }
        _ => assert_eq!(expected, actual, "{case}{path}"),
    }
}

#[test]
fn golden_hours_cases() {
    let params = params_2026().expect("params");
    for (name, text) in CASES {
        let case: Value = serde_json::from_str(text).expect("case JSON");
        let workplaces: Vec<WorkplaceRules> = case["workplaces"]
            .as_array()
            .expect("workplaces")
            .iter()
            .map(workplace)
            .collect();
        let shifts: Vec<ShiftInput> = case["shifts"]
            .as_array()
            .expect("shifts")
            .iter()
            .map(shift)
            .collect();
        let request = TotalsRequest {
            time_zone: case["time_zone"].as_str().expect("time_zone"),
            from: date(&case["from"]),
            to: date(&case["to"]),
            workplaces: &workplaces,
            shifts: &shifts,
        };
        let totals = compute_totals(&params, &request).unwrap_or_else(|e| panic!("{name}: {e}"));
        let actual = serde_json::to_value(&totals).expect("serialize");
        assert_subset(name, "", &case["expected"], &actual);
        assert_eq!(
            actual["params_version"],
            json!(params.meta.version),
            "{name}"
        );
    }
}
