//! Several workplaces in one month (T3.4, decision D5): the combined
//! **estimate** and the per-employer comparison model, behind one trait.
//! Pure: no I/O, no clock. Every figure is an estimate (הערכה), never tax
//! advice.
//!
//! # Combined model (the default, D5)
//!
//! 1. **Bases per workplace** (as in `deductions.rs`): gross = hours +
//!    bonuses + travel; taxable income and the insured income of each
//!    contribution include travel only where `travel.tax_treatment` says so.
//! 2. **Income tax once** (Established: D5, plan "Israeli rules engine"
//!    step 4): the progressive tax of [`crate::tax`] on the sum of the
//!    workplaces' taxable income, credit points applied once.
//! 3. **Contributions once** (D5, plan step 5): Bituach Leumi and health tax
//!    on the sum of the insured income of the workplaces whose checkbox for
//!    that contribution is on; the reduced-rate threshold and the ceiling
//!    are applied once to that sum. If no workplace deducts a contribution,
//!    the line is shown on the sum of all insured income with
//!    `applied: false` and amount zero (the same as `estimate_net`).
//! 4. **Split back by income share** (D5, plan step 6). Inference: each line
//!    is split by its own base, so income tax by the share of taxable
//!    income, BL by the share of BL-insured income among the workplaces that
//!    deduct BL, health tax likewise. With the default travel treatment and
//!    all boxes checked, every base is the gross, so this is "the share of
//!    the income".
//!
//! **Split rounding** ([`split_by_share`], largest remainder): each part is
//! first `floor(total × weight / Σ weights)` (exact integer arithmetic); the
//! agorot left over (fewer than the number of parts) go one each to the
//! parts with the largest discarded remainder `total × weight mod Σ
//! weights`, ties to the earlier part in input order. So the parts always
//! sum exactly to the total and the result depends only on the inputs.
//!
//! # Per-employer comparison model (D5: comparison view only)
//!
//! What each employer would withhold if it sees only its own pay.
//!
//! - **Main employer** (Inference: Form 101 claims credit points at the main
//!   job): the monthly brackets on its own taxable income, with all the
//!   credit points.
//! - **Secondary employer without tax coordination** (Established: Kol
//!   Zchut, "תיאום מס הכנסה", citing the Income Tax (Deduction from Salary
//!   and Wages) Regulations, reg. 10): a flat rate on its own taxable income,
//!   the params entry `income_tax.secondary_employment_withholding_rate_bp`
//!   (47 %); no credit points; rounded once half up. Surtax is not added
//!   (secondary source; see the params note).
//! - **Secondary employer with tax coordination** (Inference: the plan's
//!   "brackets stacked above the main job's income"; a real certificate
//!   (Form 116) fixes a rate or bracket share per employer that this only
//!   approximates): `tax(below + own) − tax(below)` with no credit points,
//!   where `below` is the taxable income of the main employer and of the
//!   secondary employers listed before it (input order). The secondary
//!   employers' unused credit points are not moved (simplest option).
//! - **Contributions** (Inference, to verify against payslips): each
//!   employer applies the reduced-rate threshold and the ceiling to its own
//!   insured income, with its own checkboxes.
//!
//! Totals of both models are exact sums of the per-workplace lines; net =
//! gross − deductions, exact.

use serde::Serialize;

use crate::deductions::{
    ContributionKind, ContributionLine, DeductionFlags, MonthlyNetParams, TravelEstimate,
    estimate_contribution, estimate_travel,
};
use crate::error::RulesError;
use crate::money::{Agorot, RateBp};
use crate::params::ParamsFile;
use crate::tax::{CreditPoints, IncomeTaxEstimate, estimate_income_tax};
use crate::worktime::Resolver;
use jiff::civil::Date;

/// Basis points in 100 %.
const BP_PER_UNIT: i128 = 10_000;

/// One workplace's pay for the month: the inputs of either model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct WorkplaceMonth {
    pub workplace_id: i64,
    /// Gross from hours (the totals' `gross_agorot`).
    pub hours_gross: Agorot,
    /// Bonuses paid in the month (taxable and insured in full).
    pub bonuses: Agorot,
    /// Fixed monthly travel amount.
    pub travel_amount: Agorot,
    /// Work days in the month (for the travel cap only).
    pub work_days: u32,
    /// The workplace's BL and health-tax checkboxes.
    pub deduct: DeductionFlags,
}

/// How a per-employer withholding was computed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WithholdingBasis {
    /// Main employer: brackets on its own income with the credit points.
    Main,
    /// Secondary employer, no tax coordination: the flat maximum rate.
    SecondaryMaxRate,
    /// Secondary employer, tax coordination: brackets stacked above the
    /// income of the employers before it.
    SecondaryCoordinated,
}

/// The withholding detail of one employer (per-employer model only).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EmployerWithholding {
    pub basis: WithholdingBasis,
    /// Taxable income of the employers stacked below (coordinated only;
    /// zero otherwise).
    pub stacked_above: Agorot,
    /// The flat rate used (`SecondaryMaxRate` only).
    pub flat_rate_bp: Option<RateBp>,
    /// Credit points applied here (main employer only).
    pub credit_points: CreditPoints,
    /// Tax before credits for this employer's part.
    pub tax_before_credits: Agorot,
    pub credit_used: Agorot,
    /// Each employer's own contribution lines.
    pub national_insurance: ContributionLine,
    pub health_tax: ContributionLine,
}

/// One workplace's lines of a month estimate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WorkplaceLines {
    pub workplace_id: i64,
    pub hours_gross: Agorot,
    pub bonuses: Agorot,
    pub travel: TravelEstimate,
    /// `hours_gross + bonuses + travel.amount`.
    pub gross: Agorot,
    /// Taxable income (travel included if taxable): the income-tax share
    /// weight in the combined model.
    pub taxable_income: Agorot,
    /// BL-insured income counted for this workplace (its share weight; zero
    /// if the workplace does not deduct BL while another does).
    pub national_insurance_base: Agorot,
    /// Health-insured income counted (as above).
    pub health_tax_base: Agorot,
    pub income_tax: Agorot,
    pub national_insurance: Agorot,
    pub health_tax: Agorot,
    /// `income_tax + national_insurance + health_tax`.
    pub total_deductions: Agorot,
    /// `gross − total_deductions`.
    pub net: Agorot,
    /// Per-employer model only.
    pub withholding: Option<EmployerWithholding>,
}

/// Which model produced a [`MonthEstimate`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelKind {
    Combined,
    PerEmployer,
}

/// The combined lines computed once on the total (combined model only).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CombinedDetail {
    pub income_tax: IncomeTaxEstimate,
    pub national_insurance: ContributionLine,
    pub health_tax: ContributionLine,
}

/// A month **estimate** (הערכה) over several workplaces. Not tax advice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MonthEstimate {
    pub model: ModelKind,
    /// In input order.
    pub workplaces: Vec<WorkplaceLines>,
    /// Sums of the workplace lines (exact).
    pub gross: Agorot,
    pub taxable_income: Agorot,
    pub income_tax: Agorot,
    pub national_insurance: Agorot,
    pub health_tax: Agorot,
    pub total_deductions: Agorot,
    pub net: Agorot,
    /// Combined model only.
    pub combined: Option<CombinedDetail>,
    pub unverified_params: Vec<String>,
}

impl MonthEstimate {
    /// The month's taxable income and income tax withheld, for the annual
    /// estimate.
    #[must_use]
    pub const fn tax_record(&self) -> crate::annual::MonthTaxRecord {
        crate::annual::MonthTaxRecord {
            taxable_income: self.taxable_income,
            income_tax_withheld: self.income_tax,
        }
    }
}

/// One interface for the month models, so the caller picks a model by data
/// ([`TaxModel`]).
pub trait MonthlyTaxModel {
    /// Estimates the month for `workplaces` (each id once) with
    /// `credit_points` (the owner's count, applied once).
    ///
    /// # Errors
    ///
    /// [`RulesError::DuplicateWorkplace`], [`RulesError::NegativeAmount`],
    /// [`RulesError::InvalidWorkplace`] (per-employer: main id not in the
    /// input), [`RulesError::OutOfRange`] on overflow.
    fn estimate_month(
        &self,
        params: &MonthlyNetParams,
        credit_points: CreditPoints,
        workplaces: &[WorkplaceMonth],
    ) -> Result<MonthEstimate, RulesError>;
}

/// The combined model (D5 default).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct CombinedModel;

/// What a secondary employer does without credit points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SecondaryWithholding {
    /// No tax coordination: the flat maximum rate.
    MaxRate,
    /// Tax coordination: brackets stacked above the employers before it.
    Coordinated,
}

/// The per-employer comparison model with its resolved parameter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PerEmployerModel {
    pub main_workplace_id: i64,
    pub secondary: SecondaryWithholding,
    /// `income_tax.secondary_employment_withholding_rate_bp`.
    pub secondary_rate_bp: RateBp,
    pub unverified: Vec<String>,
}

impl PerEmployerModel {
    /// Reads the secondary-employer rate in force on `month_date`.
    ///
    /// # Errors
    ///
    /// [`RulesError::MissingParameter`] or [`RulesError::BadParameter`].
    pub fn resolve(
        params: &ParamsFile,
        month_date: Date,
        main_workplace_id: i64,
        secondary: SecondaryWithholding,
    ) -> Result<Self, RulesError> {
        let mut r = Resolver {
            params,
            date: month_date.to_string(),
            unverified: Vec::new(),
        };
        let secondary_rate_bp = r.bp(
            "income_tax",
            "secondary_employment_withholding_rate_bp",
            None,
        )?;
        if secondary_rate_bp.0 > 10_000 {
            return Err(Resolver::bad(
                "income_tax",
                "secondary_employment_withholding_rate_bp",
            ));
        }
        Ok(Self {
            main_workplace_id,
            secondary,
            secondary_rate_bp,
            unverified: r.unverified,
        })
    }
}

/// The model choice as data (what T3.5 stores).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "model", rename_all = "snake_case")]
pub enum ModelChoice {
    Combined,
    PerEmployer {
        main_workplace_id: i64,
        secondary: SecondaryWithholding,
    },
}

/// A resolved model, picked by [`ModelChoice`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum TaxModel {
    Combined(CombinedModel),
    PerEmployer(PerEmployerModel),
}

impl TaxModel {
    /// Resolves `choice` with the parameters in force on `month_date`.
    ///
    /// # Errors
    ///
    /// As [`PerEmployerModel::resolve`].
    pub fn resolve(
        params: &ParamsFile,
        month_date: Date,
        choice: ModelChoice,
    ) -> Result<Self, RulesError> {
        Ok(match choice {
            ModelChoice::Combined => Self::Combined(CombinedModel),
            ModelChoice::PerEmployer {
                main_workplace_id,
                secondary,
            } => Self::PerEmployer(PerEmployerModel::resolve(
                params,
                month_date,
                main_workplace_id,
                secondary,
            )?),
        })
    }
}

impl MonthlyTaxModel for TaxModel {
    fn estimate_month(
        &self,
        params: &MonthlyNetParams,
        credit_points: CreditPoints,
        workplaces: &[WorkplaceMonth],
    ) -> Result<MonthEstimate, RulesError> {
        match self {
            Self::Combined(m) => m.estimate_month(params, credit_points, workplaces),
            Self::PerEmployer(m) => m.estimate_month(params, credit_points, workplaces),
        }
    }
}

/// A workplace's bases before any deduction.
struct Bases {
    input: WorkplaceMonth,
    travel: TravelEstimate,
    gross: Agorot,
    taxable: Agorot,
    bl_insured: Agorot,
    health_insured: Agorot,
}

fn bases(
    params: &MonthlyNetParams,
    workplaces: &[WorkplaceMonth],
) -> Result<Vec<Bases>, RulesError> {
    let mut out: Vec<Bases> = Vec::with_capacity(workplaces.len());
    for w in workplaces {
        if out.iter().any(|b| b.input.workplace_id == w.workplace_id) {
            return Err(RulesError::DuplicateWorkplace(w.workplace_id));
        }
        if w.hours_gross.0 < 0 {
            return Err(RulesError::NegativeAmount("hours_gross"));
        }
        if w.bonuses.0 < 0 {
            return Err(RulesError::NegativeAmount("bonuses"));
        }
        let travel = estimate_travel(&params.travel, w.travel_amount, w.work_days)?;
        let pay = add(w.hours_gross, w.bonuses)?;
        let gross = add(pay, travel.amount)?;
        let t = travel.tax_treatment;
        let pick = |counts: bool| if counts { gross } else { pay };
        out.push(Bases {
            input: *w,
            gross,
            taxable: pick(t.income_tax),
            bl_insured: pick(t.national_insurance),
            health_insured: pick(t.health_tax),
            travel,
        });
    }
    Ok(out)
}

impl Bases {
    fn lines(
        &self,
        income_tax: Agorot,
        bl: (Agorot, Agorot),
        health: (Agorot, Agorot),
        withholding: Option<EmployerWithholding>,
    ) -> Result<WorkplaceLines, RulesError> {
        let total_deductions = add(add(income_tax, bl.1)?, health.1)?;
        Ok(WorkplaceLines {
            workplace_id: self.input.workplace_id,
            hours_gross: self.input.hours_gross,
            bonuses: self.input.bonuses,
            travel: self.travel.clone(),
            gross: self.gross,
            taxable_income: self.taxable,
            national_insurance_base: bl.0,
            health_tax_base: health.0,
            income_tax,
            national_insurance: bl.1,
            health_tax: health.1,
            total_deductions,
            net: sub(self.gross, total_deductions)?,
            withholding,
        })
    }
}

fn sum<I: IntoIterator<Item = Agorot>>(items: I) -> Result<Agorot, RulesError> {
    items.into_iter().try_fold(Agorot(0), add)
}

/// Totals of the workplace lines, exact.
fn assemble(
    model: ModelKind,
    workplaces: Vec<WorkplaceLines>,
    combined: Option<CombinedDetail>,
    unverified_params: Vec<String>,
) -> Result<MonthEstimate, RulesError> {
    let gross = sum(workplaces.iter().map(|w| w.gross))?;
    let total_deductions = sum(workplaces.iter().map(|w| w.total_deductions))?;
    Ok(MonthEstimate {
        model,
        taxable_income: sum(workplaces.iter().map(|w| w.taxable_income))?,
        income_tax: sum(workplaces.iter().map(|w| w.income_tax))?,
        national_insurance: sum(workplaces.iter().map(|w| w.national_insurance))?,
        health_tax: sum(workplaces.iter().map(|w| w.health_tax))?,
        net: sub(gross, total_deductions)?,
        gross,
        total_deductions,
        workplaces,
        combined,
        unverified_params,
    })
}

/// The weights of one contribution: each workplace's insured income if it
/// deducts the contribution (or if none does), else zero.
fn contribution_weights(
    all: &[Bases],
    insured: impl Fn(&Bases) -> Agorot,
    applies: impl Fn(&Bases) -> bool,
) -> (Vec<Agorot>, bool) {
    let any = all.iter().any(&applies);
    let weights = all
        .iter()
        .map(|b| {
            if !any || applies(b) {
                insured(b)
            } else {
                Agorot(0)
            }
        })
        .collect();
    (weights, any)
}

impl MonthlyTaxModel for CombinedModel {
    fn estimate_month(
        &self,
        params: &MonthlyNetParams,
        credit_points: CreditPoints,
        workplaces: &[WorkplaceMonth],
    ) -> Result<MonthEstimate, RulesError> {
        let all = bases(params, workplaces)?;
        let taxable: Vec<Agorot> = all.iter().map(|b| b.taxable).collect();
        let income_tax =
            estimate_income_tax(&params.income_tax, sum(taxable.clone())?, credit_points)?;

        let (bl_w, bl_on) = contribution_weights(
            &all,
            |b| b.bl_insured,
            |b| b.input.deduct.national_insurance,
        );
        let (h_w, h_on) =
            contribution_weights(&all, |b| b.health_insured, |b| b.input.deduct.health_tax);
        let national_insurance = estimate_contribution(
            &params.contributions,
            ContributionKind::NationalInsurance,
            sum(bl_w.clone())?,
            bl_on,
        )?;
        let health_tax = estimate_contribution(
            &params.contributions,
            ContributionKind::HealthTax,
            sum(h_w.clone())?,
            h_on,
        )?;

        let tax_parts = split_by_share(income_tax.estimated_tax, &taxable)?;
        let bl_parts = split_by_share(national_insurance.amount, &bl_w)?;
        let h_parts = split_by_share(health_tax.amount, &h_w)?;
        let lines = all
            .iter()
            .enumerate()
            .map(|(i, b)| {
                b.lines(
                    tax_parts[i],
                    (bl_w[i], bl_parts[i]),
                    (h_w[i], h_parts[i]),
                    None,
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        assemble(
            ModelKind::Combined,
            lines,
            Some(CombinedDetail {
                income_tax,
                national_insurance,
                health_tax,
            }),
            params.unverified(),
        )
    }
}

impl MonthlyTaxModel for PerEmployerModel {
    fn estimate_month(
        &self,
        params: &MonthlyNetParams,
        credit_points: CreditPoints,
        workplaces: &[WorkplaceMonth],
    ) -> Result<MonthEstimate, RulesError> {
        let all = bases(params, workplaces)?;
        let main = all
            .iter()
            .find(|b| b.input.workplace_id == self.main_workplace_id)
            .ok_or(RulesError::InvalidWorkplace {
                workplace_id: self.main_workplace_id,
                reason: "main employer is not among the workplaces",
            })?;
        let no_credits = CreditPoints(0);
        // Stack base for coordinated secondaries: main, then earlier ones.
        let mut below = main.taxable;
        let mut lines = Vec::with_capacity(all.len());
        for b in &all {
            let is_main = b.input.workplace_id == self.main_workplace_id;
            let (basis, stacked_above, flat_rate_bp, points, before, used, tax) = if is_main {
                let t = estimate_income_tax(&params.income_tax, b.taxable, credit_points)?;
                (
                    WithholdingBasis::Main,
                    Agorot(0),
                    None,
                    credit_points,
                    t.tax_before_credits,
                    t.credit_used,
                    t.estimated_tax,
                )
            } else {
                match self.secondary {
                    SecondaryWithholding::MaxRate => {
                        let rate = self.secondary_rate_bp;
                        let tax = Agorot(round_half_up(
                            i128::from(b.taxable.0) * i128::from(rate.0),
                            BP_PER_UNIT,
                        )?);
                        (
                            WithholdingBasis::SecondaryMaxRate,
                            Agorot(0),
                            Some(rate),
                            no_credits,
                            tax,
                            Agorot(0),
                            tax,
                        )
                    }
                    SecondaryWithholding::Coordinated => {
                        let lower = estimate_income_tax(&params.income_tax, below, no_credits)?;
                        let upper = add(below, b.taxable)?;
                        let top = estimate_income_tax(&params.income_tax, upper, no_credits)?;
                        let tax = sub(top.estimated_tax, lower.estimated_tax)?;
                        let stacked_above = below;
                        below = upper;
                        (
                            WithholdingBasis::SecondaryCoordinated,
                            stacked_above,
                            None,
                            no_credits,
                            tax,
                            Agorot(0),
                            tax,
                        )
                    }
                }
            };
            let national_insurance = estimate_contribution(
                &params.contributions,
                ContributionKind::NationalInsurance,
                b.bl_insured,
                b.input.deduct.national_insurance,
            )?;
            let health_tax = estimate_contribution(
                &params.contributions,
                ContributionKind::HealthTax,
                b.health_insured,
                b.input.deduct.health_tax,
            )?;
            let bl = (b.bl_insured, national_insurance.amount);
            let health = (b.health_insured, health_tax.amount);
            lines.push(b.lines(
                tax,
                bl,
                health,
                Some(EmployerWithholding {
                    basis,
                    stacked_above,
                    flat_rate_bp,
                    credit_points: points,
                    tax_before_credits: before,
                    credit_used: used,
                    national_insurance,
                    health_tax,
                }),
            )?);
        }
        let mut unverified = params.unverified();
        for path in &self.unverified {
            if !unverified.contains(path) {
                unverified.push(path.clone());
            }
        }
        assemble(ModelKind::PerEmployer, lines, None, unverified)
    }
}

/// Splits `total` across parts in proportion to `weights`, summing exactly
/// to `total` (largest-remainder method; see the module docs).
///
/// # Errors
///
/// [`RulesError::NegativeAmount`] for a negative total or weight;
/// [`RulesError::OutOfRange`] if `total` is not zero but every weight is
/// (nothing to split by), or on overflow.
pub fn split_by_share(total: Agorot, weights: &[Agorot]) -> Result<Vec<Agorot>, RulesError> {
    if total.0 < 0 {
        return Err(RulesError::NegativeAmount("split_total"));
    }
    if weights.iter().any(|w| w.0 < 0) {
        return Err(RulesError::NegativeAmount("split_weight"));
    }
    let sum_w: i128 = weights.iter().map(|w| i128::from(w.0)).sum();
    if sum_w == 0 {
        return if total.0 == 0 {
            Ok(vec![Agorot(0); weights.len()])
        } else {
            Err(RulesError::OutOfRange)
        };
    }
    let t = i128::from(total.0);
    let mut parts = Vec::with_capacity(weights.len());
    let mut remainders = Vec::with_capacity(weights.len());
    for (i, w) in weights.iter().enumerate() {
        let exact = t * i128::from(w.0);
        parts.push(exact / sum_w);
        remainders.push((exact % sum_w, i));
    }
    let left = t - parts.iter().sum::<i128>();
    // Largest remainder first; ties to the earlier index.
    remainders.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let left = usize::try_from(left).map_err(|_| RulesError::OutOfRange)?;
    for &(_, i) in remainders.iter().take(left) {
        parts[i] += 1;
    }
    parts
        .into_iter()
        .map(|p| {
            i64::try_from(p)
                .map(Agorot)
                .map_err(|_| RulesError::OutOfRange)
        })
        .collect()
}

fn add(a: Agorot, b: Agorot) -> Result<Agorot, RulesError> {
    a.0.checked_add(b.0)
        .map(Agorot)
        .ok_or(RulesError::OutOfRange)
}

fn sub(a: Agorot, b: Agorot) -> Result<Agorot, RulesError> {
    a.0.checked_sub(b.0)
        .map(Agorot)
        .ok_or(RulesError::OutOfRange)
}

/// `numerator / denominator` rounded half up, for a non-negative numerator.
fn round_half_up(numerator: i128, denominator: i128) -> Result<i64, RulesError> {
    let q = (numerator + denominator / 2) / denominator;
    i64::try_from(q).map_err(|_| RulesError::OutOfRange)
}

#[cfg(test)]
mod tests {
    use super::{Agorot, split_by_share};

    #[test]
    fn remainder_goes_to_the_largest_fraction_then_the_earlier_part() {
        // 10 / 3 each = 3.33: one agora left, all remainders equal, first.
        let w = [Agorot(1), Agorot(1), Agorot(1)];
        assert_eq!(
            split_by_share(Agorot(10), &w),
            Ok(vec![Agorot(4), Agorot(3), Agorot(3)])
        );
        // 5 by 1:2 = 1.67 + 3.33 -> remainders 2 and 1 (of 3): first gets it.
        assert_eq!(
            split_by_share(Agorot(5), &[Agorot(1), Agorot(2)]),
            Ok(vec![Agorot(2), Agorot(3)])
        );
        assert_eq!(
            split_by_share(Agorot(0), &[Agorot(0), Agorot(0)]),
            Ok(vec![Agorot(0), Agorot(0)])
        );
        assert!(split_by_share(Agorot(1), &[Agorot(0)]).is_err());
    }
}
