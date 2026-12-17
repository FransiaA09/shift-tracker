//! Several workplaces (T3.4, D5): the combined estimate, the per-employer
//! comparison model and the annual-liability estimate.
//!
//! 2026 parameters (params/2026.json): monthly brackets 10 % to 7,010,
//! 14 % to 10,060, 20 % to 19,000, 31 % to 25,100, 35 % to 46,690, 47 %
//! above; credit point 242 per month / 2,904 per year; annual brackets are
//! the monthly ones × 12; BL 1.04 % / 7 % and health 3.23 % / 5.17 % with
//! the reduced-rate threshold 7,703; secondary employer without tax
//! coordination 47 %.
//!
//! Golden month (by hand, credit points 2.25, travel taxable and insured):
//!   A: hours 8,000 + bonus 500 + travel 300 = 8,800
//!   B: hours 4,000 + travel 200             = 4,200       total 13,000
//!
//! Combined income tax on 13,000:
//!   7,010 × 10 % = 701; 3,050 × 14 % = 427; 2,940 × 20 % = 588 -> 1,716.00
//!   credit 2.25 × 242 = 544.50 (once)            -> tax 1,171.50 = 117,150
//! BL on 13,000:     7,703 × 1.04 % = 80.1112; 5,297 × 7 % = 370.79
//!                   -> 450.9012 -> 450.90 = 45,090
//! Health on 13,000: 7,703 × 3.23 % = 248.8069; 5,297 × 5.17 % = 273.8549
//!                   -> 522.6618 -> 522.66 = 52,266
//! Split by share 8,800 : 4,200 (= 88 : 42 of 130), largest remainder:
//!   tax    117,150 × 88/130 = 79,301.538 | × 42/130 = 37,848.462
//!          floors 117,149, 1 left -> A (.538)  -> A 79,302, B 37,848
//!   BL      45,090 × 88/130 = 30,522.462 | × 42/130 = 14,567.538
//!          floors 45,089, 1 left -> B (.538)   -> A 30,522, B 14,568
//!   health  52,266 × 88/130 = 35,380.062 | × 42/130 = 16,885.938
//!          floors 52,265, 1 left -> B (.938)   -> A 35,380, B 16,886
//!   A deductions 145,204, net 880,000 − 145,204 = 734,796
//!   B deductions  69,302, net 420,000 −  69,302 = 350,698
//!   total 214,506 = 117,150 + 45,090 + 52,266; net 1,085,494
//!
//! Per-employer, main = A:
//!   A tax on 8,800: 701 + 1,790 × 14 % (250.60) = 951.60 − 544.50 = 407.10
//!   B no coordination: 4,200 × 47 % = 1,974.00
//!   B coordinated: tax(13,000) − tax(8,800) = 1,716.00 − 951.60 = 764.40
//!     (A + B = 1,171.50 = the combined tax)
//!   BL A: 80.1112 + 1,097 × 7 % (76.79) = 156.9012 -> 156.90; B: 4,200 ×
//!     1.04 % = 43.68
//!   health A: 248.8069 + 1,097 × 5.17 % (56.7149) = 305.5218 -> 305.52;
//!     B: 4,200 × 3.23 % = 135.66
#![deny(clippy::float_arithmetic)]

use proptest::prelude::*;
use shift_rules::{
    Agorot, AnnualOutcome, CombinedModel, CreditPoints, Date, DeductionFlags, IncomeTaxParams,
    ModelChoice, ModelKind, MonthTaxRecord, MonthlyNetParams, MonthlyTaxModel, NetInput,
    PerEmployerModel, RateBp, RulesError, SecondaryWithholding, TaxModel, TaxPeriod,
    WithholdingBasis, WorkplaceMonth, estimate_annual_liability, estimate_income_tax, estimate_net,
    params_2026, split_by_share,
};

const ILS: i64 = 100;
const POINTS: CreditPoints = CreditPoints(225);

fn date() -> Date {
    Date::new(2026, 6, 15).expect("valid date")
}

fn net_params() -> MonthlyNetParams {
    MonthlyNetParams::resolve(&params_2026().expect("params"), date()).expect("net params")
}

fn annual_params() -> IncomeTaxParams {
    let file = params_2026().expect("params");
    let dec = Date::new(2026, 12, 31).expect("valid date");
    IncomeTaxParams::resolve(&file, dec, TaxPeriod::Annual).expect("annual params")
}

fn per_employer(main: i64, secondary: SecondaryWithholding) -> PerEmployerModel {
    PerEmployerModel::resolve(&params_2026().expect("params"), date(), main, secondary)
        .expect("per-employer params")
}

fn wp(id: i64, hours: i64, bonus: i64, travel: i64, days: u32) -> WorkplaceMonth {
    WorkplaceMonth {
        workplace_id: id,
        hours_gross: Agorot(hours),
        bonuses: Agorot(bonus),
        travel_amount: Agorot(travel),
        work_days: days,
        deduct: DeductionFlags::ALL,
    }
}

fn golden() -> [WorkplaceMonth; 2] {
    [
        wp(1, 8_000 * ILS, 500 * ILS, 300 * ILS, 15),
        wp(2, 4_000 * ILS, 0, 200 * ILS, 10),
    ]
}

#[test]
fn golden_two_workplace_month_combined() {
    let e = CombinedModel
        .estimate_month(&net_params(), POINTS, &golden())
        .expect("estimate");
    assert_eq!(e.model, ModelKind::Combined);
    let d = e.combined.as_ref().expect("combined detail");
    assert_eq!(d.income_tax.taxable_income, Agorot(1_300_000));
    assert_eq!(d.income_tax.tax_before_credits, Agorot(171_600));
    assert_eq!(d.income_tax.credit_value, Agorot(54_450));
    assert_eq!(d.income_tax.estimated_tax, Agorot(117_150));
    assert_eq!(d.national_insurance.amount, Agorot(45_090));
    assert_eq!(d.health_tax.amount, Agorot(52_266));

    let [a, b] = &e.workplaces[..] else {
        panic!("two workplaces")
    };
    assert_eq!(
        (a.income_tax, a.national_insurance, a.health_tax),
        (Agorot(79_302), Agorot(30_522), Agorot(35_380))
    );
    assert_eq!(
        (b.income_tax, b.national_insurance, b.health_tax),
        (Agorot(37_848), Agorot(14_568), Agorot(16_886))
    );
    assert_eq!(
        (a.total_deductions, a.net),
        (Agorot(145_204), Agorot(734_796))
    );
    assert_eq!(
        (b.total_deductions, b.net),
        (Agorot(69_302), Agorot(350_698))
    );
    assert_eq!(e.gross, Agorot(1_300_000));
    assert_eq!(e.income_tax, Agorot(117_150));
    assert_eq!(e.total_deductions, Agorot(214_506));
    assert_eq!(e.net, Agorot(1_085_494));
    assert!(e.unverified_params.is_empty(), "{:?}", e.unverified_params);
}

#[test]
fn credit_points_are_applied_once_on_the_combined_income() {
    let p = net_params();
    let e = CombinedModel
        .estimate_month(&p, POINTS, &golden())
        .expect("estimate");
    // One credit of 2.25 × 242, not one per workplace.
    let once = estimate_income_tax(&p.income_tax, Agorot(1_300_000), POINTS).expect("tax");
    assert_eq!(e.income_tax, once.estimated_tax);
    assert_eq!(
        e.combined.expect("detail").income_tax.credit_used,
        Agorot(54_450)
    );
    // Taxing each workplace with its own credits would give less tax.
    let separate: i64 = golden()
        .iter()
        .map(|w| {
            let t = Agorot(w.hours_gross.0 + w.bonuses.0 + w.travel_amount.0);
            estimate_income_tax(&p.income_tax, t, POINTS)
                .expect("tax")
                .estimated_tax
                .0
        })
        .sum();
    assert!(separate < e.income_tax.0);
}

#[test]
fn golden_two_workplace_month_per_employer() {
    let p = net_params();
    let max = per_employer(1, SecondaryWithholding::MaxRate)
        .estimate_month(&p, POINTS, &golden())
        .expect("estimate");
    assert_eq!(max.model, ModelKind::PerEmployer);
    assert!(max.combined.is_none());
    let (a, b) = (&max.workplaces[0], &max.workplaces[1]);
    let aw = a.withholding.as_ref().expect("detail");
    let bw = b.withholding.as_ref().expect("detail");
    assert_eq!(aw.basis, WithholdingBasis::Main);
    assert_eq!(aw.credit_points, POINTS);
    assert_eq!(a.income_tax, Agorot(40_710));
    assert_eq!(bw.basis, WithholdingBasis::SecondaryMaxRate);
    assert_eq!(bw.flat_rate_bp, Some(RateBp(4_700)));
    assert_eq!(bw.credit_points, CreditPoints(0));
    assert_eq!(b.income_tax, Agorot(197_400));
    assert_eq!(max.income_tax, Agorot(238_110));
    assert_eq!(
        (a.national_insurance, a.health_tax),
        (Agorot(15_690), Agorot(30_552))
    );
    assert_eq!(
        (b.national_insurance, b.health_tax),
        (Agorot(4_368), Agorot(13_566))
    );
    assert_eq!(
        max.total_deductions,
        Agorot(238_110 + 15_690 + 30_552 + 4_368 + 13_566)
    );

    let coord = per_employer(1, SecondaryWithholding::Coordinated)
        .estimate_month(&p, POINTS, &golden())
        .expect("estimate");
    let b = &coord.workplaces[1];
    let bw = b.withholding.as_ref().expect("detail");
    assert_eq!(bw.basis, WithholdingBasis::SecondaryCoordinated);
    assert_eq!(bw.stacked_above, Agorot(880_000));
    assert_eq!(b.income_tax, Agorot(76_440));
    assert_eq!(coord.income_tax, Agorot(117_150));
}

#[test]
fn main_employer_can_be_any_workplace() {
    // Main = B (4,200): 4,200 × 10 % = 420.00 − 544.50 -> 0 (credit used
    // 420.00, the rest lost); A at 47 %: 8,800 × 47 % = 4,136.00.
    let e = per_employer(2, SecondaryWithholding::MaxRate)
        .estimate_month(&net_params(), POINTS, &golden())
        .expect("estimate");
    assert_eq!(e.workplaces[1].income_tax, Agorot(0));
    let bw = e.workplaces[1].withholding.as_ref().expect("detail");
    assert_eq!(bw.credit_used, Agorot(42_000));
    assert_eq!(e.workplaces[0].income_tax, Agorot(413_600));
}

#[test]
fn models_are_picked_by_data_through_one_interface() {
    let file = params_2026().expect("params");
    let p = net_params();
    let choices = [
        (ModelChoice::Combined, 117_150),
        (
            ModelChoice::PerEmployer {
                main_workplace_id: 1,
                secondary: SecondaryWithholding::MaxRate,
            },
            238_110,
        ),
        (
            ModelChoice::PerEmployer {
                main_workplace_id: 1,
                secondary: SecondaryWithholding::Coordinated,
            },
            117_150,
        ),
    ];
    for (choice, tax) in choices {
        let model: Box<dyn MonthlyTaxModel> =
            Box::new(TaxModel::resolve(&file, date(), choice).expect("model"));
        let e = model
            .estimate_month(&p, POINTS, &golden())
            .expect("estimate");
        assert_eq!(e.income_tax, Agorot(tax), "{choice:?}");
    }
}

#[test]
fn a_contribution_is_split_only_across_the_workplaces_that_deduct_it() {
    let mut w = golden();
    w[1].deduct.national_insurance = false;
    let e = CombinedModel
        .estimate_month(&net_params(), POINTS, &w)
        .expect("estimate");
    let d = e.combined.as_ref().expect("detail");
    // BL on A's 8,800 only: 156.90 (as the per-employer line above).
    assert_eq!(d.national_insurance.insured_income, Agorot(880_000));
    assert_eq!(d.national_insurance.amount, Agorot(15_690));
    assert_eq!(e.workplaces[0].national_insurance, Agorot(15_690));
    assert_eq!(e.workplaces[1].national_insurance, Agorot(0));
    assert_eq!(e.workplaces[1].national_insurance_base, Agorot(0));
    // Health still on both.
    assert_eq!(d.health_tax.amount, Agorot(52_266));
}

#[test]
fn input_errors() {
    let p = net_params();
    let dup = [wp(1, 100, 0, 0, 0), wp(1, 100, 0, 0, 0)];
    assert_eq!(
        CombinedModel.estimate_month(&p, POINTS, &dup),
        Err(RulesError::DuplicateWorkplace(1))
    );
    assert!(matches!(
        per_employer(9, SecondaryWithholding::MaxRate).estimate_month(&p, POINTS, &golden()),
        Err(RulesError::InvalidWorkplace {
            workplace_id: 9,
            ..
        })
    ));
    let neg = [wp(1, -1, 0, 0, 0)];
    assert_eq!(
        CombinedModel.estimate_month(&p, POINTS, &neg),
        Err(RulesError::NegativeAmount("hours_gross"))
    );
    let empty = CombinedModel
        .estimate_month(&p, POINTS, &[])
        .expect("empty month");
    assert_eq!((empty.gross, empty.net), (Agorot(0), Agorot(0)));
}

#[test]
fn split_by_share_edges() {
    assert_eq!(
        split_by_share(Agorot(117_150), &[Agorot(880_000), Agorot(420_000)]),
        Ok(vec![Agorot(79_302), Agorot(37_848)])
    );
    assert_eq!(
        split_by_share(Agorot(7), &[Agorot(0), Agorot(5)]),
        Ok(vec![Agorot(0), Agorot(7)])
    );
    assert_eq!(
        split_by_share(Agorot(-1), &[Agorot(1)]),
        Err(RulesError::NegativeAmount("split_total"))
    );
}

// --- Annual liability -------------------------------------------------

#[test]
fn annual_estimate_equals_withholding_for_twelve_equal_months() {
    // Annual brackets and credit are exactly the monthly ones × 12, so
    // twelve months of 13,000 owe 12 × 1,171.50 = 14,058.00:
    //   84,120 × 10 % = 8,412; 36,600 × 14 % = 5,124; 35,280 × 20 % = 7,056
    //   = 20,592 − 2.25 × 2,904 (6,534) = 14,058.00
    let month = CombinedModel
        .estimate_month(&net_params(), POINTS, &golden())
        .expect("estimate")
        .tax_record();
    let a = estimate_annual_liability(&annual_params(), POINTS, &[month; 12]).expect("annual");
    assert_eq!(a.liability.taxable_income, Agorot(15_600_000));
    assert_eq!(a.liability.estimated_tax, Agorot(1_405_800));
    assert_eq!(a.withheld, Agorot(1_405_800));
    assert_eq!(a.difference, Agorot(0));
    assert_eq!(a.outcome, AnnualOutcome::Even);
}

#[test]
fn annual_estimate_shows_the_refund_after_a_bonus_month() {
    // 11 months of 13,000 (withheld 1,171.50 each = 12,886.50) and one
    // month of 30,000 withheld monthly at:
    //   701 + 427 + 8,940 × 20 % (1,788) + 6,100 × 31 % (1,891)
    //   + 4,900 × 35 % (1,715) = 6,522.00 − 544.50 = 5,977.50
    // withheld 18,864.00. Year 173,000:
    //   8,412 + 5,124 + 52,280 × 20 % (10,456) = 23,992 − 6,534 = 17,458.00
    // difference 17,458.00 − 18,864.00 = −1,406.00 (expected refund).
    let p = net_params();
    let normal = CombinedModel
        .estimate_month(&p, POINTS, &golden())
        .expect("estimate")
        .tax_record();
    let bonus = CombinedModel
        .estimate_month(&p, POINTS, &[wp(1, 30_000 * ILS, 0, 0, 20)])
        .expect("estimate")
        .tax_record();
    assert_eq!(bonus.income_tax_withheld, Agorot(597_750));
    let mut months = vec![normal; 11];
    months.push(bonus);
    let a = estimate_annual_liability(&annual_params(), POINTS, &months).expect("annual");
    assert_eq!(a.withheld, Agorot(1_886_400));
    assert_eq!(a.liability.estimated_tax, Agorot(1_745_800));
    assert_eq!(a.difference, Agorot(-140_600));
    assert_eq!(a.outcome, AnnualOutcome::ExpectedRefund);
}

#[test]
fn annual_estimate_against_per_employer_withholding() {
    // No coordination: 12 × 2,381.10 = 28,573.20 withheld against a
    // liability of 14,058.00: refund 14,515.20.
    let m = per_employer(1, SecondaryWithholding::MaxRate)
        .estimate_month(&net_params(), POINTS, &golden())
        .expect("estimate")
        .tax_record();
    let a = estimate_annual_liability(&annual_params(), POINTS, &[m; 12]).expect("annual");
    assert_eq!(a.withheld, Agorot(2_857_320));
    assert_eq!(a.difference, Agorot(-1_451_520));
    assert_eq!(a.outcome, AnnualOutcome::ExpectedRefund);
}

#[test]
fn annual_estimate_balance_due_and_errors() {
    let low = MonthTaxRecord {
        taxable_income: Agorot(1_300_000),
        income_tax_withheld: Agorot(0),
    };
    let a = estimate_annual_liability(&annual_params(), POINTS, &[low; 12]).expect("annual");
    assert_eq!(a.difference, Agorot(1_405_800));
    assert_eq!(a.outcome, AnnualOutcome::BalanceDue);
    assert_eq!(
        estimate_annual_liability(&annual_params(), POINTS, &[low; 13]),
        Err(RulesError::InvalidPeriod)
    );
    let monthly = net_params().income_tax;
    assert!(matches!(
        estimate_annual_liability(&monthly, POINTS, &[low]),
        Err(RulesError::BadParameter { .. })
    ));
}

// --- Properties ---------------------------------------------------------

fn flags() -> impl Strategy<Value = DeductionFlags> {
    (any::<bool>(), any::<bool>()).prop_map(|(national_insurance, health_tax)| DeductionFlags {
        national_insurance,
        health_tax,
    })
}

fn workplace(id: i64) -> impl Strategy<Value = WorkplaceMonth> {
    (
        0..8_000_000_i64,
        0..1_000_000_i64,
        0..100_000_i64,
        0..27_u32,
        flags(),
    )
        .prop_map(move |(hours, bonus, travel, days, deduct)| WorkplaceMonth {
            workplace_id: id,
            hours_gross: Agorot(hours),
            bonuses: Agorot(bonus),
            travel_amount: Agorot(travel),
            work_days: days,
            deduct,
        })
}

fn workplaces() -> impl Strategy<Value = Vec<WorkplaceMonth>> {
    (1..5_usize).prop_flat_map(|n| {
        (0..n)
            .map(|i| workplace(i64::try_from(i).expect("small") + 1))
            .collect::<Vec<_>>()
    })
}

proptest! {
    #[test]
    fn split_sums_exactly(total in 0..10_000_000_i64,
                          weights in prop::collection::vec(0..10_000_000_i64, 1..6)) {
        let w: Vec<Agorot> = weights.into_iter().map(Agorot).collect();
        prop_assume!(w.iter().any(|a| a.0 > 0));
        let parts = split_by_share(Agorot(total), &w).expect("split");
        prop_assert_eq!(parts.iter().map(|p| p.0).sum::<i64>(), total);
        let sum_w: i128 = w.iter().map(|a| i128::from(a.0)).sum();
        for (p, wi) in parts.iter().zip(&w) {
            // Each part is within one agora of its exact share.
            let exact = i128::from(total) * i128::from(wi.0);
            let floor = exact / sum_w;
            prop_assert!(i128::from(p.0) == floor || i128::from(p.0) == floor + 1);
        }
    }

    #[test]
    fn combined_lines_sum_to_the_combined_totals(ws in workplaces(), points in 0..1_000_u32) {
        let e = CombinedModel
            .estimate_month(&net_params(), CreditPoints(points), &ws)
            .expect("estimate");
        let d = e.combined.as_ref().expect("detail");
        prop_assert_eq!(e.income_tax, d.income_tax.estimated_tax);
        prop_assert_eq!(e.national_insurance, d.national_insurance.amount);
        prop_assert_eq!(e.health_tax, d.health_tax.amount);
        let lines: i64 = e.workplaces.iter().map(|w| w.total_deductions.0).sum();
        prop_assert_eq!(lines, e.total_deductions.0);
        let nets: i64 = e.workplaces.iter().map(|w| w.net.0).sum();
        prop_assert_eq!(nets, e.net.0);
        prop_assert_eq!(e.gross.0 - e.total_deductions.0, e.net.0);
        for w in &e.workplaces {
            prop_assert!(w.income_tax.0 >= 0 && w.national_insurance.0 >= 0);
        }
    }

    #[test]
    fn single_workplace_combined_equals_estimate_net(w in workplace(7), points in 0..1_000_u32) {
        let p = net_params();
        let e = CombinedModel
            .estimate_month(&p, CreditPoints(points), &[w])
            .expect("estimate");
        let n = estimate_net(&p, &NetInput {
            hours_gross: w.hours_gross,
            bonuses: w.bonuses,
            travel_amount: w.travel_amount,
            work_days: w.work_days,
            credit_points: CreditPoints(points),
            deduct: w.deduct,
        }).expect("net");
        let d = e.combined.as_ref().expect("detail");
        prop_assert_eq!(&d.income_tax, &n.income_tax);
        prop_assert_eq!(&d.national_insurance, &n.national_insurance);
        prop_assert_eq!(&d.health_tax, &n.health_tax);
        prop_assert_eq!(e.gross, n.gross);
        prop_assert_eq!(e.taxable_income, n.taxable_income);
        prop_assert_eq!(e.total_deductions, n.total_deductions);
        prop_assert_eq!(e.net, n.net);
        let line = &e.workplaces[0];
        prop_assert_eq!(&line.travel, &n.travel);
        prop_assert_eq!(line.income_tax, n.income_tax.estimated_tax);
        prop_assert_eq!(line.national_insurance, n.national_insurance.amount);
        prop_assert_eq!(line.health_tax, n.health_tax.amount);
        prop_assert_eq!(line.net, n.net);
    }

    #[test]
    fn coordinated_withholding_matches_combined_when_main_uses_all_credits(
        ws in workplaces(), points in 0..1_000_u32) {
        let p = net_params();
        let points = CreditPoints(points);
        let main = ws[0].workplace_id;
        let c = CombinedModel.estimate_month(&p, points, &ws).expect("combined");
        let s = per_employer(main, SecondaryWithholding::Coordinated)
            .estimate_month(&p, points, &ws)
            .expect("per employer");
        let mw = s.workplaces[0].withholding.as_ref().expect("detail");
        let combined_credit = c.combined.as_ref().expect("detail").income_tax.credit_value;
        if mw.credit_used == combined_credit {
            // Telescoping stack: same tax, to the agora.
            prop_assert_eq!(s.income_tax, c.income_tax);
        } else {
            // Unused credit at the main job: withholding is higher.
            prop_assert!(s.income_tax >= c.income_tax);
        }
    }

    #[test]
    fn max_rate_withholding_is_never_below_coordinated(ws in workplaces(),
                                                         points in 0..1_000_u32) {
        let p = net_params();
        let points = CreditPoints(points);
        let main = ws[0].workplace_id;
        let max = per_employer(main, SecondaryWithholding::MaxRate)
            .estimate_month(&p, points, &ws).expect("max");
        let coord = per_employer(main, SecondaryWithholding::Coordinated)
            .estimate_month(&p, points, &ws).expect("coord");
        // Below the surtax threshold the stacked marginal rate is <= 47 %.
        // Each stacked line is a difference of two half-up roundings, so it
        // can exceed the flat line by one agora where both rates are 47 %.
        let slack = i64::try_from(ws.len()).expect("small");
        if coord.taxable_income.0 <= 6_013_000 {
            prop_assert!(max.income_tax.0 + slack >= coord.income_tax.0);
        }
    }

    #[test]
    fn annual_difference_is_liability_minus_withheld(
        months in prop::collection::vec((0..5_000_000_i64, 0..2_000_000_i64), 0..13),
        points in 0..1_000_u32) {
        let recs: Vec<MonthTaxRecord> = months.iter().map(|&(t, w)| MonthTaxRecord {
            taxable_income: Agorot(t), income_tax_withheld: Agorot(w) }).collect();
        let a = estimate_annual_liability(&annual_params(), CreditPoints(points), &recs)
            .expect("annual");
        let withheld: i64 = months.iter().map(|m| m.1).sum();
        prop_assert_eq!(a.withheld.0, withheld);
        prop_assert_eq!(a.difference.0, a.liability.estimated_tax.0 - withheld);
        prop_assert!(a.liability.estimated_tax.0 >= 0);
    }
}
