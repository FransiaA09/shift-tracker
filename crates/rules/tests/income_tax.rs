//! Income-tax estimate (T3.1): bracket edges, surtax edge, credit points,
//! zero floor, rounding, hand-calculated examples and properties.
//!
//! 2026 monthly parameters used below (params/2026.json, verified):
//! brackets up to 7,010 at 10 %, 10,060 at 14 %, 19,000 at 20 %, 25,100 at
//! 31 %, 46,690 at 35 %, above at 47 %; surtax 3 % above 60,130; one credit
//! point = 242 per month (2,904 per year).
//!
//! Cumulative monthly bracket tax at each bound (hand calculation):
//!   7,010:   7,010 × 10 %                  =    701.00
//!  10,060:   701 + 3,050 × 14 % (427)      =  1,128.00
//!  19,000: 1,128 + 8,940 × 20 % (1,788)    =  2,916.00
//!  25,100: 2,916 + 6,100 × 31 % (1,891)    =  4,807.00
//!  46,690: 4,807 + 21,590 × 35 % (7,556.5) = 12,363.50
//!  60,130: 12,363.5 + 13,440 × 47 % (6,316.8) = 18,680.30
#![deny(clippy::float_arithmetic)]

use proptest::prelude::*;
use shift_rules::{
    Agorot, CreditPoints, Date, IncomeTaxEstimate, IncomeTaxParams, RateBp, RulesError, TaxBracket,
    TaxPeriod, estimate_income_tax, estimate_monthly_income_tax, params_2026,
};

const ILS: i64 = 100;

fn date(y: i16, m: i8, d: i8) -> Date {
    Date::new(y, m, d).expect("valid date")
}

fn params(period: TaxPeriod) -> IncomeTaxParams {
    let file = params_2026().expect("2026 params load");
    IncomeTaxParams::resolve(&file, date(2026, 6, 15), period).expect("income tax params")
}

fn monthly(income: i64, points: u32) -> IncomeTaxEstimate {
    estimate_income_tax(
        &params(TaxPeriod::Monthly),
        Agorot(income),
        CreditPoints(points),
    )
    .expect("estimate")
}

#[test]
fn resolves_2026_monthly_parameters_from_the_file() {
    let p = params(TaxPeriod::Monthly);
    let bounds: Vec<Option<i64>> = p.brackets.iter().map(|b| b.up_to.map(|a| a.0)).collect();
    assert_eq!(
        bounds,
        [
            Some(7_010 * ILS),
            Some(10_060 * ILS),
            Some(19_000 * ILS),
            Some(25_100 * ILS),
            Some(46_690 * ILS),
            None
        ]
    );
    let rates: Vec<u32> = p.brackets.iter().map(|b| b.rate_bp.0).collect();
    assert_eq!(rates, [1_000, 1_400, 2_000, 3_100, 3_500, 4_700]);
    assert_eq!(p.surtax_threshold, Agorot(60_130 * ILS));
    assert_eq!(p.surtax_rate_bp, RateBp(300));
    assert_eq!(p.credit_point_value, Agorot(242 * ILS));
    assert!(p.unverified.is_empty(), "{:?}", p.unverified);
}

#[test]
fn no_parameters_before_2026_in_the_2026_file() {
    let file = params_2026().expect("2026 params load");
    let err = IncomeTaxParams::resolve(&file, date(2025, 12, 31), TaxPeriod::Monthly);
    assert!(matches!(err, Err(RulesError::MissingParameter { .. })));
}

/// Just below, at and just above every bracket bound and the surtax
/// threshold (±1 shekel), no credit points.
/// Columns: income in shekels, bracket tax and surtax in agorot.
#[test]
fn monthly_bracket_and_surtax_edges() {
    let table: &[(i64, i64, i64)] = &[
        (0, 0, 0),
        // 10 % / 14 %
        (7_009, 70_090, 0),
        (7_010, 70_100, 0),
        (7_011, 70_114, 0),
        // 14 % / 20 %
        (10_059, 112_786, 0),
        (10_060, 112_800, 0),
        (10_061, 112_820, 0),
        // 20 % / 31 %
        (18_999, 291_580, 0),
        (19_000, 291_600, 0),
        (19_001, 291_631, 0),
        // 31 % / 35 %
        (25_099, 480_669, 0),
        (25_100, 480_700, 0),
        (25_101, 480_735, 0),
        // 35 % / 47 %
        (46_689, 1_236_315, 0),
        (46_690, 1_236_350, 0),
        (46_691, 1_236_397, 0),
        // surtax 3 % above 60,130
        (60_129, 1_867_983, 0),
        (60_130, 1_868_030, 0),
        (60_131, 1_868_077, 3),
    ];
    for &(shekels, bracket, surtax) in table {
        let e = monthly(shekels * ILS, 0);
        assert_eq!(e.bracket_tax, Agorot(bracket), "bracket tax at {shekels}");
        assert_eq!(e.surtax, Agorot(surtax), "surtax at {shekels}");
        assert_eq!(
            e.estimated_tax,
            Agorot(bracket + surtax),
            "tax at {shekels}"
        );
    }
}

/// One agora either side of each bound: continuous brackets, one rounding.
#[test]
fn one_agora_around_bounds() {
    // 7,009.99 × 10 % = 700.999 -> 701.00; 7,010.01 adds 0.0014 -> 701.00.
    assert_eq!(monthly(700_999, 0).bracket_tax, Agorot(70_100));
    assert_eq!(monthly(701_001, 0).bracket_tax, Agorot(70_100));
    // 60,130.01: surtax 0.01 × 3 % = 0.0003 agorot -> 0.
    assert_eq!(monthly(6_013_001, 0).surtax, Agorot(0));
    // 60,130.17: 17 × 3 % = 0.51 agora -> 1 (half up).
    assert_eq!(monthly(6_013_017, 0).surtax, Agorot(1));
}

#[test]
fn rounding_half_up_once() {
    // 5 agorot × 10 % = 0.5 agora -> 1; 4 agorot -> 0.4 -> 0.
    assert_eq!(monthly(5, 0).bracket_tax, Agorot(1));
    assert_eq!(monthly(4, 0).bracket_tax, Agorot(0));
}

#[test]
fn marginal_rate() {
    assert_eq!(monthly(0, 0).marginal_rate_bp, RateBp(1_000));
    assert_eq!(monthly(7_010 * ILS, 0).marginal_rate_bp, RateBp(1_000));
    assert_eq!(monthly(7_010 * ILS + 1, 0).marginal_rate_bp, RateBp(1_400));
    assert_eq!(monthly(60_130 * ILS, 0).marginal_rate_bp, RateBp(4_700));
    assert_eq!(monthly(60_130 * ILS + 1, 0).marginal_rate_bp, RateBp(5_000));
}

/// Credit points: 2.25 × 242 = 544.50.
#[test]
fn credit_points_and_zero_floor() {
    // Columns: income (agorot), points (hundredths), credit value, tax.
    let table: &[(i64, u32, i64, i64)] = &[
        (0, 225, 54_450, 0),
        (3_000 * ILS, 225, 54_450, 0),  // 300.00 tax, credit larger
        (5_445 * ILS, 225, 54_450, 0),  // 544.50 tax = credit exactly
        (544_501, 225, 54_450, 0),      // 544.501 -> 544.50
        (5_446 * ILS, 225, 54_450, 10), // 544.60 − 544.50
        (12_000 * ILS, 0, 0, 151_600),  // no points
        (12_000 * ILS, 50, 12_100, 139_500), // 0.5 point = 121.00
        (12_000 * ILS, 1, 242, 151_358), // 0.01 point = 2.42
        (12_000 * ILS, 275, 66_550, 85_050),
    ];
    for &(income, points, credit, tax) in table {
        let e = monthly(income, points);
        assert_eq!(e.credit_value, Agorot(credit), "credit {income} {points}");
        assert_eq!(e.estimated_tax, Agorot(tax), "tax {income} {points}");
        assert_eq!(
            e.credit_used.0 + e.estimated_tax.0,
            e.tax_before_credits.0,
            "components {income} {points}"
        );
        assert!(e.credit_used <= e.credit_value);
    }
}

#[test]
fn credit_value_rounds_half_up() {
    let mut p = params(TaxPeriod::Monthly);
    // 242.01 × 0.25 = 60.5025 -> 60.50; × 0.50 = 121.005 -> 121.01.
    p.credit_point_value = Agorot(24_201);
    let at = |points| {
        estimate_income_tax(&p, Agorot(0), CreditPoints(points))
            .expect("estimate")
            .credit_value
    };
    assert_eq!(at(25), Agorot(6_050));
    assert_eq!(at(50), Agorot(12_101));
}

#[test]
fn credit_points_parse_exactly() {
    assert_eq!(CreditPoints::parse("2.25"), Ok(CreditPoints(225)));
    assert_eq!(CreditPoints::parse("2.5"), Ok(CreditPoints(250)));
    assert_eq!(CreditPoints::parse("3"), Ok(CreditPoints(300)));
    assert!(CreditPoints::parse("2.125").is_err());
    assert!(CreditPoints::parse("-1").is_err());
    assert!(CreditPoints::parse("").is_err());
}

#[test]
fn negative_income_is_rejected() {
    let r = estimate_income_tax(&params(TaxPeriod::Monthly), Agorot(-1), CreditPoints(0));
    assert_eq!(r, Err(RulesError::NegativeIncome));
}

#[test]
fn malformed_brackets_are_rejected() {
    let mut p = params(TaxPeriod::Monthly);
    p.brackets = vec![TaxBracket {
        up_to: Some(Agorot(100)),
        rate_bp: RateBp(1_000),
    }];
    assert!(matches!(
        estimate_income_tax(&p, Agorot(0), CreditPoints(0)),
        Err(RulesError::BadParameter { .. })
    ));
}

/// Golden 1: monthly 12,000.00, 2.25 points (resident man).
///   brackets: 701 + 427 + (12,000 − 10,060) × 20 % = 701 + 427 + 388 = 1,516.00
///   surtax:   0 (below 60,130)
///   credit:   2.25 × 242 = 544.50
///   tax:      1,516.00 − 544.50 = 971.50
#[test]
fn golden_monthly_12000_with_2_25_points() {
    let file = params_2026().expect("2026 params load");
    let e = estimate_monthly_income_tax(
        &file,
        date(2026, 7, 1),
        Agorot(12_000 * ILS),
        CreditPoints::parse("2.25").expect("points"),
    )
    .expect("estimate");
    assert_eq!(e.bracket_tax, Agorot(151_600));
    assert_eq!(e.surtax, Agorot(0));
    assert_eq!(e.credit_value, Agorot(54_450));
    assert_eq!(e.estimated_tax, Agorot(97_150));
    assert_eq!(e.period, TaxPeriod::Monthly);
}

/// Golden 2: monthly 70,000.00, 2.75 points (resident woman).
///   brackets: 12,363.50 + (70,000 − 46,690) × 47 % = 12,363.50 + 10,955.70 = 23,319.20
///   surtax:   (70,000 − 60,130) × 3 % = 9,870 × 3 % = 296.10
///   credit:   2.75 × 242 = 665.50
///   tax:      23,319.20 + 296.10 − 665.50 = 22,949.80
#[test]
fn golden_monthly_70000_with_surtax() {
    let e = monthly(70_000 * ILS, 275);
    assert_eq!(e.bracket_tax, Agorot(2_331_920));
    assert_eq!(e.surtax, Agorot(29_610));
    assert_eq!(e.tax_before_credits, Agorot(2_361_530));
    assert_eq!(e.credit_value, Agorot(66_550));
    assert_eq!(e.estimated_tax, Agorot(2_294_980));
}

/// Golden 3: annual 150,000.00, 2.25 points (annual parameters).
///   brackets: 84,120 × 10 % = 8,412
///           + (120,720 − 84,120) × 14 % = 36,600 × 14 % = 5,124
///           + (150,000 − 120,720) × 20 % = 29,280 × 20 % = 5,856
///           = 19,392.00
///   credit:   2.25 × 2,904 = 6,534.00
///   tax:      19,392.00 − 6,534.00 = 12,858.00
#[test]
fn golden_annual_150000_with_2_25_points() {
    let e = estimate_income_tax(
        &params(TaxPeriod::Annual),
        Agorot(150_000 * ILS),
        CreditPoints(225),
    )
    .expect("estimate");
    assert_eq!(e.bracket_tax, Agorot(1_939_200));
    assert_eq!(e.credit_value, Agorot(653_400));
    assert_eq!(e.estimated_tax, Agorot(1_285_800));
    assert_eq!(e.period, TaxPeriod::Annual);
}

/// Annual surtax edge: 721,560 (s.121B).
#[test]
fn annual_surtax_edge() {
    let p = params(TaxPeriod::Annual);
    let surtax = |shekels: i64| {
        estimate_income_tax(&p, Agorot(shekels * ILS), CreditPoints(0))
            .expect("estimate")
            .surtax
    };
    assert_eq!(surtax(721_559), Agorot(0));
    assert_eq!(surtax(721_560), Agorot(0));
    assert_eq!(surtax(721_561), Agorot(3));
}

proptest! {
    #[test]
    fn tax_never_negative(income in 0i64..20_000_000, points in 0u32..2_000) {
        let e = monthly(income, points);
        prop_assert!(e.estimated_tax.0 >= 0);
        prop_assert!(e.credit_used.0 >= 0);
        prop_assert_eq!(e.credit_used.0 + e.estimated_tax.0, e.tax_before_credits.0);
    }

    #[test]
    fn tax_never_falls_as_income_rises(
        income in 0i64..20_000_000,
        extra in 0i64..2_000_000,
        points in 0u32..1_000,
    ) {
        let low = monthly(income, points);
        let high = monthly(income + extra, points);
        prop_assert!(high.estimated_tax >= low.estimated_tax);
        prop_assert!(high.tax_before_credits >= low.tax_before_credits);
    }

    #[test]
    fn more_points_never_raise_tax(income in 0i64..20_000_000, points in 0u32..1_000, more in 0u32..500) {
        prop_assert!(monthly(income, points + more).estimated_tax <= monthly(income, points).estimated_tax);
    }
}
