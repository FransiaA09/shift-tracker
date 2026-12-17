//! Bituach Leumi, health tax, travel and the monthly net estimate (T3.2):
//! threshold and ceiling edges, checkboxes, travel cap flag, bonus effect,
//! a hand-calculated golden month and properties.
//!
//! 2026 parameters used below (params/2026.json, verified on btl.gov.il and
//! Kol Zchut): reduced-rate threshold 7,703 per month, maximum insurable
//! income 51,910; BL 1.04 % reduced / 7 % full; health 3.23 % reduced /
//! 5.17 % full; travel at most 22.60 per work day, taxable and insured
//! (D12).
//!
//! Hand calculation at the edges (agorot; exact value in parentheses,
//! rounded half up once per line):
//!   BL at 7,703:      770,300 × 1.04 %                         (8,011.12)
//!   BL at 51,910:     8,011.12 + 4,420,700 × 7 % (309,449)     (317,460.12)
//!   health at 7,703:  770,300 × 3.23 %                         (24,880.69)
//!   health at 51,910: 24,880.69 + 4,420,700 × 5.17 % (228,550.19)
//!                                                              (253,430.88)
#![deny(clippy::float_arithmetic)]

use proptest::prelude::*;
use shift_rules::{
    Agorot, ContributionKind, ContributionParams, CreditPoints, Date, DeductionFlags,
    MonthlyNetParams, NetInput, RateBp, RulesError, TravelParams, estimate_contribution,
    estimate_contributions, estimate_monthly_net, estimate_net, estimate_travel, params_2026,
};

const ILS: i64 = 100;

fn date(y: i16, m: i8, d: i8) -> Date {
    Date::new(y, m, d).expect("valid date")
}

fn contribution_params() -> ContributionParams {
    let file = params_2026().expect("2026 params load");
    ContributionParams::resolve(&file, date(2026, 6, 15)).expect("contribution params")
}

fn net_params() -> MonthlyNetParams {
    let file = params_2026().expect("2026 params load");
    MonthlyNetParams::resolve(&file, date(2026, 6, 15)).expect("net params")
}

fn input(hours_gross: i64, bonuses: i64, travel: i64, days: u32) -> NetInput {
    NetInput {
        hours_gross: Agorot(hours_gross),
        bonuses: Agorot(bonuses),
        travel_amount: Agorot(travel),
        work_days: days,
        credit_points: CreditPoints(225),
        deduct: DeductionFlags::ALL,
    }
}

#[test]
fn resolves_2026_contribution_parameters_from_the_file() {
    let p = contribution_params();
    assert_eq!(p.reduced_rate_threshold, Agorot(7_703 * ILS));
    assert_eq!(p.ceiling, Agorot(51_910 * ILS));
    assert_eq!(p.bl_reduced_rate_bp, RateBp(104));
    assert_eq!(p.bl_full_rate_bp, RateBp(700));
    assert_eq!(p.health_reduced_rate_bp, RateBp(323));
    assert_eq!(p.health_full_rate_bp, RateBp(517));
    assert!(p.unverified.is_empty(), "{:?}", p.unverified);
}

#[test]
fn threshold_and_ceiling_are_not_in_force_before_2026() {
    let file = params_2026().expect("2026 params load");
    let err = ContributionParams::resolve(&file, date(2025, 12, 31));
    assert!(matches!(err, Err(RulesError::MissingParameter { .. })));
}

/// Below, at and above the threshold and the ceiling (±1 shekel).
/// Columns: income in shekels, BL and health in agorot (hand-calculated,
/// see the header), reduced slice, full slice, above-ceiling slice (ILS).
#[test]
fn threshold_and_ceiling_edges() {
    let table: &[(i64, i64, i64, i64, i64, i64)] = &[
        (0, 0, 0, 0, 0, 0),
        // 100 × 1.04 % = 1.04 → 1; 100 × 3.23 % = 3.23 → 3.
        (1, 1, 3, 1, 0, 0),
        // 770,200 × 1.04 % = 8,010.08; × 3.23 % = 24,877.46.
        (7_702, 8_010, 24_877, 7_702, 0, 0),
        (7_703, 8_011, 24_881, 7_703, 0, 0),
        // + 100 × 7 % = 7 → 8,018.12; + 100 × 5.17 % = 5.17 → 24,885.86.
        (7_704, 8_018, 24_886, 7_703, 1, 0),
        // 8,011.12 + 4,420,600 × 7 % = 317,453.12;
        // 24,880.69 + 4,420,600 × 5.17 % = 253,425.71.
        (51_909, 317_453, 253_426, 7_703, 44_206, 0),
        (51_910, 317_460, 253_431, 7_703, 44_207, 0),
        (51_911, 317_460, 253_431, 7_703, 44_207, 1),
        (100_000, 317_460, 253_431, 7_703, 44_207, 48_090),
    ];
    let p = contribution_params();
    for &(ils, bl, health, reduced, full, above) in table {
        let e =
            estimate_contributions(&p, Agorot(ils * ILS), DeductionFlags::ALL).expect("estimate");
        assert_eq!(e.national_insurance.amount, Agorot(bl), "BL at {ils}");
        assert_eq!(e.health_tax.amount, Agorot(health), "health at {ils}");
        assert_eq!(e.total, Agorot(bl + health), "total at {ils}");
        for line in [&e.national_insurance, &e.health_tax] {
            assert_eq!(line.reduced_slice, Agorot(reduced * ILS), "{ils}");
            assert_eq!(line.full_slice, Agorot(full * ILS), "{ils}");
            assert_eq!(line.above_ceiling, Agorot(above * ILS), "{ils}");
        }
    }
}

#[test]
fn unchecked_contributions_are_zero_but_keep_their_slices() {
    let p = contribution_params();
    let flags = DeductionFlags {
        national_insurance: false,
        health_tax: true,
    };
    let e = estimate_contributions(&p, Agorot(10_000 * ILS), flags).expect("estimate");
    assert!(!e.national_insurance.applied);
    assert_eq!(e.national_insurance.amount, Agorot(0));
    assert_eq!(e.national_insurance.full_slice, Agorot(2_297 * ILS));
    assert!(e.health_tax.applied);
    assert!(e.health_tax.amount.0 > 0);
    assert_eq!(e.total, e.health_tax.amount);

    let none = DeductionFlags {
        national_insurance: false,
        health_tax: false,
    };
    let e = estimate_contributions(&p, Agorot(10_000 * ILS), none).expect("estimate");
    assert_eq!(e.total, Agorot(0));
}

#[test]
fn negative_inputs_are_rejected() {
    let p = contribution_params();
    let bl = ContributionKind::NationalInsurance;
    assert_eq!(
        estimate_contribution(&p, bl, Agorot(-1), true),
        Err(RulesError::NegativeAmount("insured_income"))
    );
    let n = net_params();
    assert_eq!(
        estimate_net(&n, &input(-1, 0, 0, 0)),
        Err(RulesError::NegativeAmount("hours_gross"))
    );
    assert_eq!(
        estimate_net(&n, &input(0, -1, 0, 0)),
        Err(RulesError::NegativeAmount("bonuses"))
    );
    assert_eq!(
        estimate_net(&n, &input(0, 0, -1, 0)),
        Err(RulesError::NegativeAmount("travel_amount"))
    );
}

#[test]
fn travel_parameters_and_default_treatment() {
    let file = params_2026().expect("2026 params load");
    let t = TravelParams::resolve(&file, date(2026, 6, 15)).expect("travel params");
    assert_eq!(t.max_daily_reimbursement, Agorot(2_260));
    assert!(t.tax_treatment.income_tax);
    assert!(t.tax_treatment.national_insurance);
    assert!(t.tax_treatment.health_tax);
}

/// Cap = 22.60 × days. Columns: amount (agorot), days, cap, over-cap.
#[test]
fn travel_over_cap_flag() {
    let file = params_2026().expect("2026 params load");
    let t = TravelParams::resolve(&file, date(2026, 6, 15)).expect("travel params");
    let table: &[(i64, u32, i64, bool)] = &[
        (0, 0, 0, false),
        (100, 0, 0, true),
        (33_899, 15, 33_900, false),
        (33_900, 15, 33_900, false),
        (33_901, 15, 33_900, true),
        (50_000, 22, 49_720, true),
    ];
    for &(amount, days, cap, over) in table {
        let e = estimate_travel(&t, Agorot(amount), days).expect("travel");
        assert_eq!(e.cap, Agorot(cap), "{amount} / {days}");
        assert_eq!(e.over_cap, over, "{amount} / {days}");
        // The flag never changes the amount.
        assert_eq!(e.amount, Agorot(amount));
    }
}

#[test]
fn travel_over_cap_still_counts_in_gross() {
    let n = net_params();
    let e = estimate_net(&n, &input(5_000 * ILS, 0, 500 * ILS, 10)).expect("net");
    assert!(e.travel.over_cap);
    assert_eq!(e.travel.cap, Agorot(226 * ILS));
    assert_eq!(e.gross, Agorot(5_500 * ILS));
    assert_eq!(e.taxable_income, Agorot(5_500 * ILS));
    assert_eq!(e.national_insurance.insured_income, Agorot(5_500 * ILS));
}

#[test]
fn non_taxable_travel_is_paid_but_not_taxed_or_insured() {
    let mut n = net_params();
    n.travel.tax_treatment.income_tax = false;
    n.travel.tax_treatment.national_insurance = false;
    n.travel.tax_treatment.health_tax = false;
    let e = estimate_net(&n, &input(8_000 * ILS, 0, 300 * ILS, 15)).expect("net");
    assert_eq!(e.gross, Agorot(8_300 * ILS));
    assert_eq!(e.taxable_income, Agorot(8_000 * ILS));
    assert_eq!(e.national_insurance.insured_income, Agorot(8_000 * ILS));
    assert_eq!(e.health_tax.insured_income, Agorot(8_000 * ILS));
}

#[test]
fn a_bonus_raises_gross_and_every_deduction() {
    let n = net_params();
    let without = estimate_net(&n, &input(7_000 * ILS, 0, 0, 20)).expect("net");
    let with = estimate_net(&n, &input(7_000 * ILS, 1_500 * ILS, 0, 20)).expect("net");
    assert_eq!(with.gross.0 - without.gross.0, 1_500 * ILS);
    assert!(with.income_tax.estimated_tax > without.income_tax.estimated_tax);
    assert!(with.national_insurance.amount > without.national_insurance.amount);
    assert!(with.health_tax.amount > without.health_tax.amount);
    assert!(with.net > without.net);
    // The bonus crosses the 7,703 threshold: 797 shekels at the full rates.
    // BL without: 7,000 × 1.04 % = 72.80 shekels.
    // BL with: 7,703 × 1.04 % (80.1112) + 797 × 7 % (55.79) = 135.9012
    // shekels → 13,590 agorot.
    assert_eq!(without.national_insurance.amount, Agorot(7_280));
    assert_eq!(with.national_insurance.amount, Agorot(13_590));
}

/// Golden month (hand-calculated, 2026 parameters, 2.25 credit points):
/// hours gross 8,000 + bonus 500 + travel 300 for 15 days.
///
///   travel cap   = 22.60 × 15 = 339.00; 300 ≤ 339 → not over cap
///   gross        = 8,000 + 500 + 300                     = 8,800.00
///   taxable      = 8,800 (travel taxable, D12)
///   bracket tax  = 7,010 × 10 % (701) + 1,790 × 14 % (250.60) = 951.60
///   surtax       = 0 (below 60,130)
///   credit       = 2.25 × 242                              = 544.50
///   income tax   = 951.60 − 544.50                         = 407.10
///   BL           = 7,703 × 1.04 % (80.1112)
///                + 1,097 × 7 %    (76.79)    = 156.9012    → 156.90
///   health       = 7,703 × 3.23 % (248.8069)
///                + 1,097 × 5.17 % (56.7149)  = 305.5218    → 305.52
///   deductions   = 407.10 + 156.90 + 305.52                = 869.52
///   net          = 8,800.00 − 869.52                       = 7,930.48
#[test]
fn golden_month_hand_calculated() {
    let file = params_2026().expect("2026 params load");
    let e = estimate_monthly_net(
        &file,
        date(2026, 6, 1),
        &input(8_000 * ILS, 500 * ILS, 300 * ILS, 15),
    )
    .expect("net");
    assert_eq!(e.travel.cap, Agorot(33_900));
    assert!(!e.travel.over_cap);
    assert_eq!(e.gross, Agorot(880_000));
    assert_eq!(e.taxable_income, Agorot(880_000));
    assert_eq!(e.income_tax.bracket_tax, Agorot(95_160));
    assert_eq!(e.income_tax.surtax, Agorot(0));
    assert_eq!(e.income_tax.credit_value, Agorot(54_450));
    assert_eq!(e.income_tax.estimated_tax, Agorot(40_710));
    assert_eq!(e.national_insurance.amount, Agorot(15_690));
    assert_eq!(e.health_tax.amount, Agorot(30_552));
    assert_eq!(e.total_deductions, Agorot(86_952));
    assert_eq!(e.net, Agorot(793_048));
    assert!(e.unverified_params.is_empty(), "{:?}", e.unverified_params);
}

#[test]
fn net_estimate_serializes_every_line() {
    let n = net_params();
    let e = estimate_net(&n, &input(8_000 * ILS, 0, 0, 0)).expect("net");
    let json = serde_json::to_value(&e).expect("serialize");
    for key in [
        "hours_gross",
        "bonuses",
        "travel",
        "gross",
        "taxable_income",
        "income_tax",
        "national_insurance",
        "health_tax",
        "total_deductions",
        "net",
        "unverified_params",
    ] {
        assert!(json.get(key).is_some(), "missing {key}");
    }
    assert_eq!(json["national_insurance"]["kind"], "national_insurance");
}

proptest! {
    #[test]
    fn contributions_never_negative_and_never_fall(a in 0i64..20_000_000, d in 0i64..2_000_000) {
        let p = contribution_params();
        let lo = estimate_contributions(&p, Agorot(a), DeductionFlags::ALL).expect("lo");
        let hi = estimate_contributions(&p, Agorot(a + d), DeductionFlags::ALL).expect("hi");
        prop_assert!(lo.total.0 >= 0);
        prop_assert!(hi.national_insurance.amount >= lo.national_insurance.amount);
        prop_assert!(hi.health_tax.amount >= lo.health_tax.amount);
        for line in [&lo.national_insurance, &lo.health_tax] {
            prop_assert_eq!(
                line.reduced_slice.0 + line.full_slice.0 + line.above_ceiling.0,
                a
            );
        }
    }

    #[test]
    fn net_lines_add_up(
        hours in 0i64..10_000_000,
        bonus in 0i64..2_000_000,
        travel in 0i64..100_000,
        days in 0u32..31,
    ) {
        let n = net_params();
        let e = estimate_net(&n, &input(hours, bonus, travel, days)).expect("net");
        prop_assert_eq!(e.gross.0, hours + bonus + travel);
        prop_assert_eq!(
            e.total_deductions.0,
            e.income_tax.estimated_tax.0 + e.national_insurance.amount.0 + e.health_tax.amount.0
        );
        prop_assert_eq!(e.net.0, e.gross.0 - e.total_deductions.0);
        prop_assert!(e.net <= e.gross);
        prop_assert!(e.net.0 >= 0);
    }
}
