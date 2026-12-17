//! Tests of the embedded 2026 parameter file and of the loader's rule 3
//! enforcement.
#![deny(clippy::float_arithmetic)]

use serde_json::Value;
use shift_rules::{
    Agorot, ConflictStatus, LoadError, ParamStatus, Problem, load_params, params_2026,
};

const RAW_2026: &str = include_str!("../params/2026.json");

fn loaded() -> shift_rules::ParamsFile {
    match params_2026() {
        Ok(p) => p,
        Err(e) => panic!("embedded 2026.json must load: {e}"),
    }
}

#[test]
fn embedded_2026_parses_and_validates() {
    let p = loaded();
    assert_eq!(p.meta.year, 2026);
    assert_ne!(p.meta.version, "");
    assert_eq!(p.validate(), []);
}

/// Rule 3, checked on the raw JSON independently of the typed model: every
/// entry has a `source_url` key; every verified entry has `verified_at`.
#[test]
fn rule_3_every_entry_has_source_url_and_verified_entries_have_date() {
    let raw: Value = serde_json::from_str(RAW_2026).expect("valid JSON");
    let groups = raw["parameters"].as_object().expect("parameters object");
    let mut count = 0;
    for (group, names) in groups {
        for (name, entries) in names.as_object().expect("group object") {
            for (i, e) in entries
                .as_array()
                .expect("entries array")
                .iter()
                .enumerate()
            {
                count += 1;
                let path = format!("{group}.{name}[{i}]");
                let obj = e.as_object().expect("entry object");
                assert!(obj.contains_key("source_url"), "{path}: no source_url key");
                if obj.get("status").and_then(Value::as_str) == Some("verified") {
                    assert!(
                        obj.get("verified_at").and_then(Value::as_str).is_some(),
                        "{path}: verified without verified_at"
                    );
                    assert!(
                        obj.get("source_url").and_then(Value::as_str).is_some(),
                        "{path}: verified with null source_url"
                    );
                }
            }
        }
    }
    assert_eq!(count, loaded().iter_entries().count());
}

#[test]
fn spot_values_convert_to_agorot() {
    let p = loaded();
    let first = |g: &str, n: &str| p.entries(g, n).expect(n)[0].value_agorot();
    assert_eq!(
        first(
            "national_insurance_employee",
            "reduced_rate_threshold_monthly"
        ),
        Ok(Agorot(770_300))
    );
    assert_eq!(first("minimum_wage", "hourly_182"), Ok(Agorot(3_432)));
    let wage = p.entries("minimum_wage", "monthly").expect("monthly");
    assert_eq!(wage[1].value_agorot(), Ok(Agorot(644_385)));
    assert_eq!(wage[1].effective_from.as_deref(), Some("2026-04-01"));
}

#[test]
fn no_conflict_is_open_after_c9_was_resolved_at_t4_1() {
    let p = loaded();
    let open: Vec<&str> = p
        .conflicts
        .iter()
        .filter(|c| c.status == ConflictStatus::Open)
        .map(|c| c.id.as_str())
        .collect();
    assert!(
        open.is_empty(),
        "a new open conflict must be reported to the conductor: {open:?}"
    );
    for c in &p.conflicts {
        if c.status == ConflictStatus::Resolved {
            assert!(c.resolved_at.is_some(), "{} resolved without date", c.id);
        }
    }
    // C9's parameter stays to_verify (the five-day rule is an Inference).
    let c9 = p
        .entries("annual_leave", "gross_to_net_conversion")
        .expect("C9 entry");
    assert!(c9.iter().all(|e| e.status == ParamStatus::ToVerify));
}

#[test]
fn no_entry_in_conflict_status() {
    let p = loaded();
    let in_conflict: Vec<String> = p
        .iter_entries()
        .filter(|(_, _, _, e)| e.status == ParamStatus::Conflict)
        .map(|(g, n, i, _)| format!("{g}.{n}[{i}]"))
        .collect();
    assert!(in_conflict.is_empty(), "{in_conflict:?}");
}

#[test]
fn unverified_lists_exactly_the_non_verified_entries() {
    let p = loaded();
    let listed: Vec<String> = p
        .unverified()
        .iter()
        .map(|u| format!("{}.{}[{}]", u.group, u.name, u.index))
        .collect();
    assert_eq!(
        listed,
        [
            "annual_leave.gross_to_net_conversion[0]",
            "holiday_pay.paid_holidays_count_hourly[0]",
            "hours_of_work.weekly_rest_overtime_rates[0]",
            "hours_of_work.weekly_rest_substitute_day[0]",
            "income_tax.shift_work_credit[0]",
            "sick_pay.daily_wage_basis_hourly[0]",
        ]
    );
    assert!(
        p.unverified()
            .iter()
            .all(|u| u.status != ParamStatus::Verified)
    );
}

// ---- Loader rejects files that break rule 3 or the money format ----

fn file_with_entry(entry: &str) -> String {
    format!(
        r#"{{"meta": {{"year": 2026, "version": "test"}},
            "parameters": {{"g": {{"p": [{entry}]}}}},
            "conflicts": []}}"#
    )
}

const GOOD: &str = r#"{"value": "7010", "unit": "ILS_per_month", "effective_from": "2026-01-01",
  "status": "verified", "source_url": "https://www.gov.il/x", "source_type": "primary",
  "verified_at": "2026-12-16"}"#;

fn problems(entry: &str) -> Vec<Problem> {
    match load_params(&file_with_entry(entry)) {
        Ok(_) => Vec::new(),
        Err(LoadError::Invalid(v)) => v.into_iter().map(|v| v.problem).collect(),
        Err(LoadError::Json(e)) => panic!("unexpected JSON error: {e}"),
    }
}

#[test]
fn good_minimal_entry_loads() {
    assert_eq!(problems(GOOD), []);
}

#[test]
fn missing_source_url_key_is_rejected() {
    let entry = GOOD.replace(r#""source_url": "https://www.gov.il/x","#, "");
    assert!(matches!(
        load_params(&file_with_entry(&entry)),
        Err(LoadError::Json(_))
    ));
}

#[test]
fn verified_without_verified_at_is_rejected() {
    let entry = GOOD.replace(r#""verified_at": "2026-12-16""#, r#""verified_at": null"#);
    assert_eq!(problems(&entry), [Problem::VerifiedWithoutVerifiedAt]);
}

#[test]
fn verified_with_secondary_source_is_rejected() {
    let entry = GOOD.replace(r#""primary""#, r#""secondary""#);
    assert_eq!(problems(&entry), [Problem::VerifiedWithoutPrimarySource]);
}

#[test]
fn money_with_three_decimals_is_rejected() {
    let entry = GOOD.replace(r#""7010""#, r#""1.234""#);
    assert!(matches!(
        problems(&entry).as_slice(),
        [Problem::BadMoney(_, _)]
    ));
}

#[test]
fn negative_money_is_rejected() {
    let entry = GOOD.replace(r#""7010""#, r#""-7010""#);
    assert!(matches!(
        problems(&entry).as_slice(),
        [Problem::BadMoney(_, _)]
    ));
}

#[test]
fn money_as_json_number_is_rejected() {
    let entry = GOOD.replace(r#""7010""#, "7010.5");
    assert_eq!(
        problems(&entry),
        [Problem::MoneyNotAString, Problem::FloatNumber]
    );
}

#[test]
fn bracket_money_keys_are_checked() {
    let entry = GOOD.replace(
        r#""7010""#,
        r#"[{"up_to_ils": "7010.001", "rate_bp": 1000}, {"up_to_ils": null, "rate_bp": 4700}]"#,
    );
    assert!(matches!(
        problems(&entry).as_slice(),
        [Problem::BadMoney(_, _)]
    ));
}

#[test]
fn unknown_status_is_rejected() {
    let entry = GOOD.replace(r#""verified","#, r#""approved","#);
    assert!(matches!(
        load_params(&file_with_entry(&entry)),
        Err(LoadError::Json(_))
    ));
}

#[test]
fn conflict_status_needs_an_open_conflict() {
    let entry = GOOD.replace(r#""verified","#, r#""conflict","#);
    assert_eq!(
        problems(&entry),
        [Problem::ConflictStatusWithoutOpenConflict]
    );
}
