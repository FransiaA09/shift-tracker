//! Leave ledger (T4.1): entitlement tables, seniority boundaries, accrual
//! caps (below / at / above), balances and hand-calculated golden examples.

use proptest::prelude::*;
use shift_rules::{
    AccrualBasis, Date, EntitlementSource, LeaveDays, LeaveInput, LeaveKind, LeaveParams,
    LeaveTaken, LeaveWarning, OpeningBalance, RulesError, SickOverride, VacationOverride, WeekType,
    Weekday, leave_balances, params_2026, prorate_by_days_worked, recuperation_days,
    seniority_year, seniority_year_bounds, sick_month_accrual, statutory_work_days,
    vacation_entitlement,
};

fn d(y: i16, m: i8, day: i8) -> Date {
    Date::new(y, m, day).expect("valid date")
}

fn lp() -> LeaveParams {
    LeaveParams::resolve(&params_2026().expect("params"), d(2026, 12, 17)).expect("leave params")
}

fn input(start: Date, week_type: WeekType, basis: AccrualBasis) -> LeaveInput {
    LeaveInput {
        workplace_id: 1,
        employment_start: start,
        week_type,
        basis,
        vacation_overrides: Vec::new(),
        sick_override: SickOverride::default(),
        opening: None,
        work_days: Vec::new(),
        taken: Vec::new(),
    }
}

fn taken(date: Date, kind: LeaveKind, hundredths: i64) -> LeaveTaken {
    LeaveTaken {
        date,
        kind,
        amount: LeaveDays(hundredths),
    }
}

/// Every date in `[from, to]` whose weekday is in `days`.
fn weekdays(from: Date, to: Date, days: &[Weekday]) -> Vec<Date> {
    let mut out = Vec::new();
    let mut cur = from;
    while cur <= to {
        if days.contains(&cur.weekday()) {
            out.push(cur);
        }
        cur = cur.tomorrow().expect("date");
    }
    out
}

// ------------------------------------------------------------ parameters

#[test]
fn params_resolve_with_the_law_values() {
    let p = lp();
    assert_eq!(p.rest_days_five_day, 2);
    assert_eq!(p.rest_days_six_day, 1);
    assert_eq!(p.proration_min_work_days, 200);
    assert_eq!(p.short_employment_min_work_days, 75);
    assert_eq!(p.carry_into_following_years, 2);
    assert_eq!(p.sick_per_full_month, LeaveDays(150));
    assert_eq!(p.sick_cap, LeaveDays(9_000));
    assert_eq!(p.sick_divisor_five_day, 2_166);
    assert_eq!(p.sick_divisor_six_day, 2_500);
    assert_eq!(p.recuperation_day_value.0, 45_150);
    assert_eq!(
        p.unverified,
        ["annual_leave.gross_to_net_conversion".to_owned()]
    );
}

#[test]
fn six_day_conversion_matches_every_kol_zchut_row() {
    let p = lp();
    // Kol Zchut six-day table (display reference): years 1-5: 14, 6: 16,
    // 7: 18, 8: 19, 9: 20, 10: 21, 11: 22, 12: 23, 13+: 24.
    let kz = [
        (1, 14),
        (5, 14),
        (6, 16),
        (7, 18),
        (8, 19),
        (9, 20),
        (10, 21),
        (11, 22),
        (12, 23),
        (13, 24),
        (14, 24),
        (40, 24),
    ];
    for (year, net) in kz {
        let (_, days) = statutory_work_days(&p, WeekType::SixDay, year).expect("row");
        assert_eq!(days, LeaveDays::days(net), "year {year}");
    }
}

#[test]
fn five_day_conversion_matches_kol_zchut_except_c9() {
    let p = lp();
    // year: (calendar days per law s.3(a), Kol Zchut net, engine net)
    // engine: gross - 2 * floor(gross / 7).
    let rows = [
        (1, 16, 12, 12),  // 16 - 2*2
        (5, 16, 12, 12),  // last year of the first row
        (6, 18, 14, 14),  // 18 - 2*2
        (7, 21, 15, 15),  // 21 - 2*3
        (12, 26, 20, 20), // 26 - 2*3
        (13, 27, 20, 21), // C9: 27 - 2*3 = 21; Kol Zchut prints 20
        (14, 28, 20, 20), // 28 - 2*4
    ];
    for (year, gross, kz, engine) in rows {
        let (g, net) = statutory_work_days(&p, WeekType::FiveDay, year).expect("row");
        assert_eq!(g, gross, "year {year}");
        assert_eq!(net, LeaveDays::days(engine), "year {year}");
        if year != 13 {
            assert_eq!(engine, kz, "year {year}");
        }
    }
    assert_eq!(
        statutory_work_days(&p, WeekType::FiveDay, 0),
        Err(RulesError::OutOfRange)
    );
}

#[test]
fn contract_override_wins_only_for_its_years() {
    let p = lp();
    let overrides = [VacationOverride {
        years_from: 1,
        years_to: Some(2),
        days: LeaveDays(1_450),
    }];
    let y2 = vacation_entitlement(&p, WeekType::FiveDay, &overrides, 2).expect("y2");
    assert_eq!(y2.days, LeaveDays(1_450));
    assert_eq!(y2.source, EntitlementSource::Contract);
    assert_eq!(y2.statutory_work_days, LeaveDays(1_200));
    let y3 = vacation_entitlement(&p, WeekType::FiveDay, &overrides, 3).expect("y3");
    assert_eq!(y3.days, LeaveDays(1_200));
    assert_eq!(y3.source, EntitlementSource::Statutory);
}

// ------------------------------------------------------------- seniority

#[test]
fn seniority_year_boundaries() {
    let start = d(2024, 3, 15);
    assert_eq!(seniority_year(start, start), Ok(1));
    assert_eq!(seniority_year(start, d(2025, 3, 14)), Ok(1));
    assert_eq!(seniority_year(start, d(2025, 3, 15)), Ok(2));
    assert_eq!(seniority_year(start, d(2029, 3, 14)), Ok(5));
    assert_eq!(seniority_year(start, d(2029, 3, 15)), Ok(6));
    assert_eq!(
        seniority_year(start, d(2024, 3, 14)),
        Err(RulesError::InvalidPeriod)
    );
    assert_eq!(
        seniority_year_bounds(start, 2),
        Ok((d(2025, 3, 15), d(2026, 3, 14)))
    );
    assert_eq!(seniority_year_bounds(start, 0), Err(RulesError::OutOfRange));
}

#[test]
fn leap_day_start_clamps_to_28_february() {
    let start = d(2024, 2, 29);
    assert_eq!(seniority_year(start, d(2025, 2, 27)), Ok(1));
    assert_eq!(seniority_year(start, d(2025, 2, 28)), Ok(2));
    assert_eq!(seniority_year(start, d(2028, 2, 28)), Ok(4));
    assert_eq!(seniority_year(start, d(2028, 2, 29)), Ok(5));
    assert_eq!(
        seniority_year_bounds(start, 1),
        Ok((d(2024, 2, 29), d(2025, 2, 27)))
    );
}

#[test]
fn entitlement_steps_up_at_the_year_5_to_6_boundary() {
    // Six-day week, full time, started 2020-01-01. Year 5 ends 2024-12-31,
    // year 6 starts 2025-01-01 with 16 work days instead of 14.
    let p = lp();
    let w = input(d(2020, 1, 1), WeekType::SixDay, AccrualBasis::FullTime);
    let end5 = leave_balances(&p, &w, d(2024, 12, 31)).expect("y5");
    assert_eq!(end5.seniority_year, 5);
    assert_eq!(end5.vacation.entitlement.days, LeaveDays(1_400));
    // 5 full years x 14 days.
    assert_eq!(end5.vacation.accrued, LeaveDays(7_000));
    let first6 = leave_balances(&p, &w, d(2025, 1, 1)).expect("y6");
    assert_eq!(first6.seniority_year, 6);
    assert_eq!(first6.vacation.entitlement.days, LeaveDays(1_600));
    // + floor(1600 * 1 / 365) = 4.
    assert_eq!(first6.vacation.accrued, LeaveDays(7_004));
    let end6 = leave_balances(&p, &w, d(2025, 12, 31)).expect("end 6");
    assert_eq!(end6.vacation.accrued, LeaveDays(8_600));
}

// ------------------------------------------------------------- proration

#[test]
fn days_worked_proration_edges() {
    let full = LeaveDays(1_200);
    // Below 200: 12 * w / 200, fractions of a day dropped (law s.3(b)).
    assert_eq!(prorate_by_days_worked(full, 0, 200), LeaveDays(0));
    assert_eq!(prorate_by_days_worked(full, 16, 200), LeaveDays(0)); // 0.96
    assert_eq!(prorate_by_days_worked(full, 17, 200), LeaveDays(100)); // 1.02
    assert_eq!(prorate_by_days_worked(full, 150, 200), LeaveDays(900)); // 9.00
    assert_eq!(prorate_by_days_worked(full, 199, 200), LeaveDays(1_100)); // 11.94
    // At and above 200: the full entitlement.
    assert_eq!(prorate_by_days_worked(full, 200, 200), full);
    assert_eq!(prorate_by_days_worked(full, 260, 200), full);
}

#[test]
fn recuperation_days_by_seniority() {
    let p = lp();
    assert_eq!(recuperation_days(&p, 0), None);
    assert_eq!(recuperation_days(&p, 1), Some(5));
    assert_eq!(recuperation_days(&p, 2), Some(6));
    assert_eq!(recuperation_days(&p, 3), Some(6));
    assert_eq!(recuperation_days(&p, 4), Some(7));
    assert_eq!(recuperation_days(&p, 10), Some(7));
    assert_eq!(recuperation_days(&p, 11), Some(8));
    assert_eq!(recuperation_days(&p, 16), Some(9));
    assert_eq!(recuperation_days(&p, 19), Some(9));
    assert_eq!(recuperation_days(&p, 20), Some(10));
    assert_eq!(recuperation_days(&p, 35), Some(10));
}

// ------------------------------------------------------------------ sick

#[test]
fn sick_partial_month_accrual() {
    // Kol Zchut example: 10 days / 21.66 x 1.5 = 0.6925 -> 0.69.
    assert_eq!(
        sick_month_accrual(LeaveDays(150), 2_166, false, 10),
        LeaveDays(69)
    );
    // Six-day: 10 / 25 x 1.5 = 0.60.
    assert_eq!(
        sick_month_accrual(LeaveDays(150), 2_500, false, 10),
        LeaveDays(60)
    );
    // 21 days: 1.4543 -> 1.45; 22 days: 1.5235 -> capped at a full month.
    assert_eq!(
        sick_month_accrual(LeaveDays(150), 2_166, false, 21),
        LeaveDays(145)
    );
    assert_eq!(
        sick_month_accrual(LeaveDays(150), 2_166, false, 22),
        LeaveDays(150)
    );
    assert_eq!(
        sick_month_accrual(LeaveDays(150), 2_166, false, 0),
        LeaveDays(0)
    );
    assert_eq!(
        sick_month_accrual(LeaveDays(150), 2_166, true, 0),
        LeaveDays(150)
    );
}

/// One full month of sick accrual on top of `opening`; returns
/// (balance, accrued, `lost_to_cap`).
fn sick_after_one_month(opening: i64, cap: Option<i64>) -> (i64, i64, i64) {
    let p = lp();
    let mut w = input(d(2020, 1, 1), WeekType::FiveDay, AccrualBasis::FullTime);
    w.opening = Some(OpeningBalance {
        date: d(2026, 4, 30),
        vacation: LeaveDays(0),
        sick: LeaveDays(opening),
    });
    w.sick_override.cap = cap.map(LeaveDays);
    let b = leave_balances(&p, &w, d(2026, 5, 31)).expect("ledger");
    (b.sick.balance.0, b.sick.accrued.0, b.sick.lost_to_cap.0)
}

#[test]
fn sick_cap_below_at_and_above() {
    // Cap 90 days = 9000.
    assert_eq!(sick_after_one_month(8_800, None), (8_950, 150, 0)); // below
    assert_eq!(sick_after_one_month(8_850, None), (9_000, 150, 0)); // reaches it
    assert_eq!(sick_after_one_month(8_900, None), (9_000, 100, 50)); // crosses it
    assert_eq!(sick_after_one_month(9_000, None), (9_000, 0, 150)); // at it
    assert_eq!(sick_after_one_month(9_100, None), (9_100, 0, 150)); // above (kept)
    // A contract cap replaces the law's.
    assert_eq!(sick_after_one_month(9_000, Some(12_000)), (9_150, 150, 0));
}

#[test]
fn sick_taken_beyond_balance_is_uncovered() {
    let p = lp();
    let mut w = input(d(2026, 1, 1), WeekType::FiveDay, AccrualBasis::FullTime);
    // Jan accrues 1.5 on 31 Jan; 3 days taken on 10 Feb; Feb accrues 1.5.
    w.taken = vec![taken(d(2026, 2, 10), LeaveKind::Sick, 300)];
    let b = leave_balances(&p, &w, d(2026, 2, 28)).expect("ledger");
    assert_eq!(b.sick.taken, LeaveDays(150));
    assert_eq!(b.sick.uncovered_taken, LeaveDays(150));
    assert_eq!(b.sick.balance, LeaveDays(150));
    assert!(b.warnings.contains(&LeaveWarning::SickTakenBeyondBalance));
}

#[test]
fn sick_month_not_credited_before_its_last_day() {
    let p = lp();
    let w = input(d(2026, 1, 1), WeekType::FiveDay, AccrualBasis::FullTime);
    assert_eq!(
        leave_balances(&p, &w, d(2026, 1, 30))
            .expect("l")
            .sick
            .balance,
        LeaveDays(0)
    );
    assert_eq!(
        leave_balances(&p, &w, d(2026, 1, 31))
            .expect("l")
            .sick
            .balance,
        LeaveDays(150)
    );
}

// --------------------------------------------------------------- balance

#[test]
fn vacation_negative_and_carry_window_flags() {
    let p = lp();
    let mut w = input(d(2026, 1, 1), WeekType::FiveDay, AccrualBasis::FullTime);
    w.taken = vec![taken(d(2026, 1, 5), LeaveKind::Vacation, 200)];
    let b = leave_balances(&p, &w, d(2026, 1, 10)).expect("ledger");
    // floor(1200 * 10 / 365) = 32; 32 - 200 = -168.
    assert_eq!(b.vacation.balance, LeaveDays(-168));
    assert!(b.warnings.contains(&LeaveWarning::VacationBalanceNegative));

    let mut w = input(d(2020, 1, 1), WeekType::FiveDay, AccrualBasis::FullTime);
    let at = d(2026, 12, 31); // end of year 7: window = years 5, 6, 7.
    let b = leave_balances(&p, &w, at).expect("ledger");
    // 12+12+12+12+12+14+15 = 89 days accrued, none taken.
    assert_eq!(b.vacation.balance, LeaveDays(8_900));
    // Window: 12 + 14 + 15 = 41 days.
    assert_eq!(b.vacation.carry_window, LeaveDays(4_100));
    assert!(b.warnings.contains(&LeaveWarning::VacationAboveCarryWindow));
    // Taking 48 days brings the balance to exactly the window: no flag.
    w.taken = vec![taken(d(2026, 6, 1), LeaveKind::Vacation, 4_800)];
    let b = leave_balances(&p, &w, at).expect("ledger");
    assert_eq!(b.vacation.balance, LeaveDays(4_100));
    assert!(!b.warnings.contains(&LeaveWarning::VacationAboveCarryWindow));
}

#[test]
fn contract_override_removes_the_unverified_conversion() {
    let p = lp();
    let mut w = input(d(2026, 1, 1), WeekType::FiveDay, AccrualBasis::FullTime);
    let b = leave_balances(&p, &w, d(2026, 6, 30)).expect("ledger");
    assert_eq!(b.unverified, ["annual_leave.gross_to_net_conversion"]);
    w.vacation_overrides = vec![VacationOverride {
        years_from: 1,
        years_to: None,
        days: LeaveDays(1_500),
    }];
    let b = leave_balances(&p, &w, d(2026, 6, 30)).expect("ledger");
    assert_eq!(b.unverified, Vec::<String>::new());
    assert_eq!(b.vacation.entitlement.source, EntitlementSource::Contract);
}

#[test]
fn invalid_inputs_are_rejected() {
    let p = lp();
    let base = input(d(2026, 1, 1), WeekType::FiveDay, AccrualBasis::FullTime);
    assert_eq!(
        leave_balances(&p, &base, d(2025, 12, 31)).map(|_| ()),
        Err(RulesError::InvalidPeriod)
    );
    let mut w = base.clone();
    w.taken = vec![taken(d(2026, 2, 1), LeaveKind::Sick, 0)];
    assert!(matches!(
        leave_balances(&p, &w, d(2026, 3, 1)),
        Err(RulesError::InvalidWorkplace { .. })
    ));
    let mut w = base.clone();
    w.work_days = vec![d(2025, 12, 1)];
    assert!(matches!(
        leave_balances(&p, &w, d(2026, 3, 1)),
        Err(RulesError::InvalidWorkplace { .. })
    ));
    let mut w = base;
    w.opening = Some(OpeningBalance {
        date: d(2026, 5, 1),
        vacation: LeaveDays(0),
        sick: LeaveDays(0),
    });
    assert_eq!(
        leave_balances(&p, &w, d(2026, 4, 1)).map(|_| ()),
        Err(RulesError::InvalidPeriod)
    );
}

// ---------------------------------------------------------------- golden

/// Full time, five-day week, started 2025-03-01, no opening balance,
/// balances at the end of 2026-06-30.
#[test]
fn golden_full_time_five_day() {
    let p = lp();
    let mut w = input(d(2025, 3, 1), WeekType::FiveDay, AccrualBasis::FullTime);
    w.taken = vec![
        taken(d(2025, 8, 10), LeaveKind::Vacation, 300),
        taken(d(2026, 4, 5), LeaveKind::Vacation, 50),
        taken(d(2025, 11, 2), LeaveKind::Sick, 100),
        taken(d(2025, 11, 3), LeaveKind::Sick, 100),
    ];
    let b = leave_balances(&p, &w, d(2026, 6, 30)).expect("ledger");
    assert_eq!(b.seniority_year, 2);
    // Vacation. Year 1 (2025-03-01..2026-02-28): law 16 calendar days,
    // five-day: 16 - 2*floor(16/7) = 12 days = 1200, fully accrued.
    // Year 2 (2026-03-01..2027-02-28, 365 days): elapsed to 30 June =
    // 31 + 30 + 31 + 30 = 122 days; floor(1200 * 122 / 365) =
    // floor(401.09) = 401. Accrued 1200 + 401 = 1601.
    // Taken 3 + 0.5 days = 350. Balance 1601 - 350 = 1251 (12.51 days).
    assert_eq!(b.vacation.accrued, LeaveDays(1_601));
    assert_eq!(b.vacation.taken, LeaveDays(350));
    assert_eq!(b.vacation.balance, LeaveDays(1_251));
    // Sick. Full months March 2025 .. June 2026 = 16 months x 1.5 = 24 days
    // = 2400; taken 2 days = 200; balance 2200 (22 days), far below 90.
    assert_eq!(b.sick.accrued, LeaveDays(2_400));
    assert_eq!(b.sick.taken, LeaveDays(200));
    assert_eq!(b.sick.balance, LeaveDays(2_200));
    assert_eq!(b.sick.lost_to_cap, LeaveDays(0));
    // Recuperation: 1 completed year -> 5 days.
    assert_eq!(b.recuperation_days, Some(5));
    assert!(b.warnings.is_empty(), "{:?}", b.warnings);
}

/// Hourly, five-day week, started Thursday 2026-01-15, works every Sunday,
/// Tuesday and Thursday; balances at the end of 2026-03-31.
#[test]
fn golden_hourly_days_worked() {
    let p = lp();
    let mut w = input(d(2026, 1, 15), WeekType::FiveDay, AccrualBasis::DaysWorked);
    let days = [Weekday::Sunday, Weekday::Tuesday, Weekday::Thursday];
    w.work_days = weekdays(d(2026, 1, 15), d(2026, 3, 31), &days);
    // January from the 15th: Thu 15, 22, 29; Sun 18, 25; Tue 20, 27 = 7.
    // February (1 Feb is a Sunday): 4 + 4 + 4 = 12.
    // March (1 Mar is a Sunday): Sun 5, Tue 5, Thu 4 = 14. Total 33.
    assert_eq!(w.work_days.len(), 33);
    let b = leave_balances(&p, &w, d(2026, 3, 31)).expect("ledger");
    // Vacation: 12 days x 33 / 200 = 1.98 -> 1 whole day = 100.
    assert_eq!(b.vacation.accrued, LeaveDays(100));
    // Sick, per month w / 21.66 x 1.5, half up to the hundredth:
    // Jan 7 -> 0.4847 -> 0.48; Feb 12 -> 0.8310 -> 0.83;
    // Mar 14 -> 0.9695 -> 0.97. Total 2.28 = 228.
    assert_eq!(b.sick.accrued, LeaveDays(228));
    // 33 work days < 75: by law no leave but a 4 % supplement; flagged.
    assert!(b.warnings.contains(&LeaveWarning::ShortEmployment));
    assert_eq!(b.recuperation_days, None);
}

/// Opening balance from a payslip mid-year: only later events count.
#[test]
fn golden_opening_balance() {
    let p = lp();
    let mut w = input(d(2025, 3, 1), WeekType::FiveDay, AccrualBasis::FullTime);
    w.opening = Some(OpeningBalance {
        date: d(2026, 3, 31),
        vacation: LeaveDays(1_000),
        sick: LeaveDays(2_000),
    });
    w.taken = vec![
        taken(d(2026, 3, 20), LeaveKind::Vacation, 100), // inside the opening
        taken(d(2026, 4, 5), LeaveKind::Vacation, 50),
    ];
    let b = leave_balances(&p, &w, d(2026, 6, 30)).expect("ledger");
    // Year 2 accrual: at 30 June floor(1200*122/365) = 401; at 31 March
    // floor(1200*31/365) = floor(101.9) = 101. Accrued 300.
    // Balance 1000 + 300 - 50 = 1250.
    assert_eq!(b.vacation.accrued, LeaveDays(300));
    assert_eq!(b.vacation.balance, LeaveDays(1_250));
    // Sick: April, May, June = 3 x 150 = 450; 2000 + 450 = 2450.
    assert_eq!(b.sick.balance, LeaveDays(2_450));
}

// ------------------------------------------------------------ properties

proptest! {
    #[test]
    fn vacation_accrual_never_falls_and_balances_add_up(
        offset in 0_i64..2_000,
        step in 0_i64..400,
        six in any::<bool>(),
        hourly in any::<bool>(),
        pattern in 0_u8..128,
    ) {
        let p = lp();
        let start = d(2022, 2, 28);
        let week = if six { WeekType::SixDay } else { WeekType::FiveDay };
        let basis = if hourly { AccrualBasis::DaysWorked } else { AccrualBasis::FullTime };
        let mut w = input(start, week, basis);
        let all = [
            Weekday::Sunday, Weekday::Monday, Weekday::Tuesday, Weekday::Wednesday,
            Weekday::Thursday, Weekday::Friday, Weekday::Saturday,
        ];
        let chosen: Vec<Weekday> = all
            .iter()
            .enumerate()
            .filter(|(i, _)| pattern & (1 << i) != 0)
            .map(|(_, w)| *w)
            .collect();
        w.work_days = weekdays(start, d(2028, 6, 30), &chosen);
        let span = |n: i64| jiff::Span::new().days(n);
        let a = start.checked_add(span(offset)).expect("date");
        let b = a.checked_add(span(step)).expect("date");
        let la = leave_balances(&p, &w, a).expect("a");
        let lb = leave_balances(&p, &w, b).expect("b");
        prop_assert!(lb.vacation.accrued >= la.vacation.accrued);
        prop_assert!(lb.sick.accrued >= la.sick.accrued);
        prop_assert!(lb.sick.balance <= lb.sick.cap);
        prop_assert_eq!(
            lb.vacation.balance.0,
            lb.vacation.opening.0 + lb.vacation.accrued.0 - lb.vacation.taken.0
        );
        prop_assert_eq!(
            lb.sick.balance.0,
            lb.sick.opening.0 + lb.sick.accrued.0 - lb.sick.taken.0
        );
    }

    #[test]
    fn sick_balance_respects_the_cap(opening in 0_i64..9_000, months in 0_i64..120) {
        let p = lp();
        let mut w = input(d(2015, 1, 1), WeekType::FiveDay, AccrualBasis::FullTime);
        w.opening = Some(OpeningBalance {
            date: d(2016, 12, 31),
            vacation: LeaveDays(0),
            sick: LeaveDays(opening),
        });
        let first = d(2017, 1, 1);
        let at = first
            .checked_add(jiff::Span::new().months(months))
            .expect("date")
            .last_of_month();
        let b = leave_balances(&p, &w, at).expect("ledger");
        prop_assert!(b.sick.balance.0 <= 9_000);
        prop_assert_eq!(
            b.sick.accrued.0 + b.sick.lost_to_cap.0,
            (months + 1) * 150
        );
    }
}
