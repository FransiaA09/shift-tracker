//! Employee Bituach Leumi and health tax, travel, and the monthly net
//! **estimate** (T3.2). Pure: no I/O, no clock. Every figure is an estimate
//! (הערכה), never tax advice.
//!
//! Model (each step labelled per rule 4):
//!
//! 1. **Parameters** (Established, `params/<year>.json`, groups
//!    `national_insurance_employee` and `travel`; source: btl.gov.il rates
//!    page for salaried employees, Kol Zchut for travel): the reduced-rate
//!    threshold, the maximum insurable income (ceiling), the reduced and full
//!    rates of each contribution, the travel daily maximum and the travel
//!    tax treatment are read for the month: the last entry in force on the
//!    given date. The published threshold and ceiling are used as printed,
//!    never derived from the average wage (conflict C5). Nothing is
//!    hard-coded here (rule 3).
//! 2. **Two slices** (Established, BTL page): insured income up to and
//!    including the threshold is charged at the reduced rate; the part above
//!    it, up to and including the ceiling, at the full rate; the part above
//!    the ceiling is not charged. Health tax uses the same threshold and
//!    ceiling with its own rates. Continuous slices as in `tax.rs`
//!    (Inference: whole-shekel bounds, the difference at an edge is below
//!    one agora).
//! 3. **Per-workplace checkboxes** (owner input): a contribution that is
//!    not deducted is reported with amount zero and `applied: false`; the
//!    slices are still shown.
//! 4. **Travel** (Established: extension order on travel expenses 2016,
//!    s.2, via Kol Zchut): the employer's obligation is at most the daily
//!    maximum per work day. The engine only *flags* a fixed monthly amount
//!    above `daily maximum × work days`; the amount paid still counts in
//!    full. Its tax treatment (income tax, BL, health) is the params entry
//!    `travel.tax_treatment` (D12: owner-approved default, all three true).
//! 5. **Net** = gross paid (hours + bonuses + travel) − income tax − BL −
//!    health. Taxable income and insured income include travel only where
//!    the treatment says so. Income tax comes from [`crate::tax`].
//!
//! **Rounding** (engine decision, half up to the agora, once per line):
//! - each contribution: the exact sum `reduced slice × reduced bp + full
//!   slice × full bp` (in 1/10 000 agora) is rounded once;
//! - income tax: as documented in `tax.rs`;
//! - travel cap: `daily maximum agorot × days` is exact (no rounding);
//! - net and totals are exact sums and differences of the rounded lines, so
//!   the shown lines always add up to the shown net.

use serde::Serialize;

use crate::error::RulesError;
use crate::money::{Agorot, RateBp};
use crate::params::ParamsFile;
use crate::tax::{
    CreditPoints, IncomeTaxEstimate, IncomeTaxParams, TaxPeriod, estimate_income_tax,
};
use crate::worktime::Resolver;
use jiff::civil::Date;

/// Basis points in 100 %.
const BP_PER_UNIT: i128 = 10_000;

/// Which employee contribution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ContributionKind {
    /// Bituach Leumi (דמי ביטוח לאומי), employee share.
    NationalInsurance,
    /// Health tax (דמי ביטוח בריאות).
    HealthTax,
}

/// Whether each contribution is deducted (the per-workplace checkboxes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct DeductionFlags {
    pub national_insurance: bool,
    pub health_tax: bool,
}

impl DeductionFlags {
    /// Both deducted (the usual case for a salaried employee).
    pub const ALL: Self = Self {
        national_insurance: true,
        health_tax: true,
    };

    const fn applies(self, kind: ContributionKind) -> bool {
        match kind {
            ContributionKind::NationalInsurance => self.national_insurance,
            ContributionKind::HealthTax => self.health_tax,
        }
    }
}

/// The contribution parameters of one month, read from the params file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ContributionParams {
    /// Income up to and including this is charged at the reduced rate.
    pub reduced_rate_threshold: Agorot,
    /// Maximum insurable income: nothing is charged above it.
    pub ceiling: Agorot,
    pub bl_reduced_rate_bp: RateBp,
    pub bl_full_rate_bp: RateBp,
    pub health_reduced_rate_bp: RateBp,
    pub health_full_rate_bp: RateBp,
    /// Parameter paths read whose entry is not `verified`.
    pub unverified: Vec<String>,
}

impl ContributionParams {
    /// Reads the parameters in force on `month_date` (any date in the
    /// month).
    ///
    /// # Errors
    ///
    /// [`RulesError::MissingParameter`] if no entry is in force;
    /// [`RulesError::BadParameter`] for a wrong shape or a ceiling below the
    /// threshold.
    pub fn resolve(params: &ParamsFile, month_date: Date) -> Result<Self, RulesError> {
        const G: &str = "national_insurance_employee";
        let mut r = Resolver {
            params,
            date: month_date.to_string(),
            unverified: Vec::new(),
        };
        let threshold_name = "reduced_rate_threshold_monthly";
        let ceiling_name = "max_insurable_income_monthly";
        let reduced_rate_threshold = r
            .entry(G, threshold_name)?
            .value_agorot()
            .map_err(|_| Resolver::bad(G, threshold_name))?;
        let ceiling = r
            .entry(G, ceiling_name)?
            .value_agorot()
            .map_err(|_| Resolver::bad(G, ceiling_name))?;
        if ceiling < reduced_rate_threshold {
            return Err(Resolver::bad(G, ceiling_name));
        }
        Ok(Self {
            reduced_rate_threshold,
            ceiling,
            bl_reduced_rate_bp: r.bp(G, "bl_reduced_rate_bp", None)?,
            bl_full_rate_bp: r.bp(G, "bl_full_rate_bp", None)?,
            health_reduced_rate_bp: r.bp(G, "health_reduced_rate_bp", None)?,
            health_full_rate_bp: r.bp(G, "health_full_rate_bp", None)?,
            unverified: r.unverified,
        })
    }

    const fn rates(&self, kind: ContributionKind) -> (RateBp, RateBp) {
        match kind {
            ContributionKind::NationalInsurance => (self.bl_reduced_rate_bp, self.bl_full_rate_bp),
            ContributionKind::HealthTax => (self.health_reduced_rate_bp, self.health_full_rate_bp),
        }
    }
}

/// One contribution line of the estimate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ContributionLine {
    pub kind: ContributionKind,
    /// The insured income the line was computed on.
    pub insured_income: Agorot,
    /// Part of the income up to and including the threshold.
    pub reduced_slice: Agorot,
    /// Part above the threshold, up to and including the ceiling.
    pub full_slice: Agorot,
    /// Part above the ceiling (not charged).
    pub above_ceiling: Agorot,
    pub reduced_rate_bp: RateBp,
    pub full_rate_bp: RateBp,
    /// Whether the workplace deducts this contribution.
    pub applied: bool,
    /// Estimated amount, rounded once half up; zero when not applied.
    pub amount: Agorot,
}

/// Estimates one contribution on `insured_income` for the month of
/// `params`.
///
/// # Errors
///
/// [`RulesError::NegativeAmount`] for a negative income;
/// [`RulesError::OutOfRange`] if the result does not fit in `i64` agorot.
pub fn estimate_contribution(
    params: &ContributionParams,
    kind: ContributionKind,
    insured_income: Agorot,
    applied: bool,
) -> Result<ContributionLine, RulesError> {
    if insured_income.0 < 0 {
        return Err(RulesError::NegativeAmount("insured_income"));
    }
    let income = insured_income.0;
    let threshold = params.reduced_rate_threshold.0;
    let ceiling = params.ceiling.0;
    let reduced_slice = income.min(threshold);
    let full_slice = income.min(ceiling) - reduced_slice;
    let above_ceiling = income - reduced_slice - full_slice;
    let (reduced_rate_bp, full_rate_bp) = params.rates(kind);
    let amount = if applied {
        let exact = i128::from(reduced_slice) * i128::from(reduced_rate_bp.0)
            + i128::from(full_slice) * i128::from(full_rate_bp.0);
        round_half_up(exact, BP_PER_UNIT)?
    } else {
        0
    };
    Ok(ContributionLine {
        kind,
        insured_income,
        reduced_slice: Agorot(reduced_slice),
        full_slice: Agorot(full_slice),
        above_ceiling: Agorot(above_ceiling),
        reduced_rate_bp,
        full_rate_bp,
        applied,
        amount: Agorot(amount),
    })
}

/// Both contributions on the same insured income.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ContributionsEstimate {
    pub national_insurance: ContributionLine,
    pub health_tax: ContributionLine,
    /// `national_insurance.amount + health_tax.amount`.
    pub total: Agorot,
    pub unverified_params: Vec<String>,
}

/// Estimates BL and health tax for one month on `insured_income`.
///
/// # Errors
///
/// As [`estimate_contribution`].
pub fn estimate_contributions(
    params: &ContributionParams,
    insured_income: Agorot,
    flags: DeductionFlags,
) -> Result<ContributionsEstimate, RulesError> {
    let bl = ContributionKind::NationalInsurance;
    let health = ContributionKind::HealthTax;
    let national_insurance = estimate_contribution(params, bl, insured_income, flags.applies(bl))?;
    let health_tax = estimate_contribution(params, health, insured_income, flags.applies(health))?;
    Ok(ContributionsEstimate {
        total: add(national_insurance.amount, health_tax.amount)?,
        national_insurance,
        health_tax,
        unverified_params: params.unverified.clone(),
    })
}

/// How the travel amount is treated (params `travel.tax_treatment`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct TravelTaxTreatment {
    /// Counts as taxable income for income tax.
    pub income_tax: bool,
    /// Counts as insured income for Bituach Leumi.
    pub national_insurance: bool,
    /// Counts as insured income for health tax.
    pub health_tax: bool,
}

/// The travel parameters of one month.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TravelParams {
    /// The employer's maximum per work day.
    pub max_daily_reimbursement: Agorot,
    /// The default tax treatment (D12).
    pub tax_treatment: TravelTaxTreatment,
    pub unverified: Vec<String>,
}

impl TravelParams {
    /// Reads the travel parameters in force on `month_date`.
    ///
    /// # Errors
    ///
    /// [`RulesError::MissingParameter`] or [`RulesError::BadParameter`].
    pub fn resolve(params: &ParamsFile, month_date: Date) -> Result<Self, RulesError> {
        const G: &str = "travel";
        let mut r = Resolver {
            params,
            date: month_date.to_string(),
            unverified: Vec::new(),
        };
        let max_name = "max_daily_reimbursement";
        let max_daily_reimbursement = r
            .entry(G, max_name)?
            .value_agorot()
            .map_err(|_| Resolver::bad(G, max_name))?;
        let t = "tax_treatment";
        let mut flag = |field: &str| {
            r.value(G, t, Some(field))?
                .as_bool()
                .ok_or_else(|| Resolver::bad(G, t))
        };
        let tax_treatment = TravelTaxTreatment {
            income_tax: flag("income_tax")?,
            national_insurance: flag("national_insurance")?,
            health_tax: flag("health_tax")?,
        };
        Ok(Self {
            max_daily_reimbursement,
            tax_treatment,
            unverified: r.unverified,
        })
    }
}

/// The travel line of the estimate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TravelEstimate {
    /// The fixed monthly amount; counts in full even when over the cap.
    pub amount: Agorot,
    pub work_days: u32,
    /// `max_daily_reimbursement × work_days` (exact).
    pub cap: Agorot,
    /// `amount > cap`. A flag only; it changes no amount.
    pub over_cap: bool,
    pub tax_treatment: TravelTaxTreatment,
}

/// Travel for one month: the amount, the cap and the over-cap flag.
///
/// # Errors
///
/// [`RulesError::NegativeAmount`] for a negative amount;
/// [`RulesError::OutOfRange`] if the cap does not fit in `i64`.
pub fn estimate_travel(
    params: &TravelParams,
    monthly_amount: Agorot,
    work_days: u32,
) -> Result<TravelEstimate, RulesError> {
    if monthly_amount.0 < 0 {
        return Err(RulesError::NegativeAmount("travel_amount"));
    }
    let cap = params
        .max_daily_reimbursement
        .0
        .checked_mul(i64::from(work_days))
        .ok_or(RulesError::OutOfRange)?;
    Ok(TravelEstimate {
        amount: monthly_amount,
        work_days,
        cap: Agorot(cap),
        over_cap: monthly_amount.0 > cap,
        tax_treatment: params.tax_treatment,
    })
}

/// Every parameter the monthly net estimate needs, resolved once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MonthlyNetParams {
    pub income_tax: IncomeTaxParams,
    pub contributions: ContributionParams,
    pub travel: TravelParams,
}

impl MonthlyNetParams {
    /// Resolves the monthly parameters in force on `month_date`.
    ///
    /// # Errors
    ///
    /// As the `resolve` of each part.
    pub fn resolve(params: &ParamsFile, month_date: Date) -> Result<Self, RulesError> {
        Ok(Self {
            income_tax: IncomeTaxParams::resolve(params, month_date, TaxPeriod::Monthly)?,
            contributions: ContributionParams::resolve(params, month_date)?,
            travel: TravelParams::resolve(params, month_date)?,
        })
    }

    pub(crate) fn unverified(&self) -> Vec<String> {
        let mut out = Vec::new();
        for path in self
            .income_tax
            .unverified
            .iter()
            .chain(&self.contributions.unverified)
            .chain(&self.travel.unverified)
        {
            if !out.contains(path) {
                out.push(path.clone());
            }
        }
        out
    }
}

/// The inputs of one month's net estimate (one workplace for now; T3.4
/// combines workplaces by summing gross parts before calling the same
/// steps).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct NetInput {
    /// Gross from hours (the totals' `gross_agorot`).
    pub hours_gross: Agorot,
    /// Bonuses paid in the month (taxable and insured in full).
    pub bonuses: Agorot,
    /// Fixed monthly travel amount.
    pub travel_amount: Agorot,
    /// Work days in the month (for the travel cap only).
    pub work_days: u32,
    pub credit_points: CreditPoints,
    pub deduct: DeductionFlags,
}

/// A monthly net **estimate** (הערכה) with every line, ready to store as
/// `detail_json`. Not tax advice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NetEstimate {
    pub hours_gross: Agorot,
    pub bonuses: Agorot,
    pub travel: TravelEstimate,
    /// Everything paid: `hours_gross + bonuses + travel.amount`.
    pub gross: Agorot,
    /// Income for income tax (travel included if taxable).
    pub taxable_income: Agorot,
    pub income_tax: IncomeTaxEstimate,
    pub national_insurance: ContributionLine,
    pub health_tax: ContributionLine,
    /// `income_tax.estimated_tax + national_insurance.amount +
    /// health_tax.amount`.
    pub total_deductions: Agorot,
    /// `gross − total_deductions`.
    pub net: Agorot,
    pub unverified_params: Vec<String>,
}

/// Estimates one month's net pay from already resolved parameters.
///
/// # Errors
///
/// [`RulesError::NegativeAmount`] for a negative input;
/// [`RulesError::OutOfRange`] on overflow; as [`estimate_income_tax`].
pub fn estimate_net(
    params: &MonthlyNetParams,
    input: &NetInput,
) -> Result<NetEstimate, RulesError> {
    if input.hours_gross.0 < 0 {
        return Err(RulesError::NegativeAmount("hours_gross"));
    }
    if input.bonuses.0 < 0 {
        return Err(RulesError::NegativeAmount("bonuses"));
    }
    let travel = estimate_travel(&params.travel, input.travel_amount, input.work_days)?;
    let pay = add(input.hours_gross, input.bonuses)?;
    let gross = add(pay, travel.amount)?;
    let with_travel = |counts: bool| if counts { gross } else { pay };
    let treatment = travel.tax_treatment;

    let taxable_income = with_travel(treatment.income_tax);
    let income_tax = estimate_income_tax(&params.income_tax, taxable_income, input.credit_points)?;
    let bl = ContributionKind::NationalInsurance;
    let national_insurance = estimate_contribution(
        &params.contributions,
        bl,
        with_travel(treatment.national_insurance),
        input.deduct.applies(bl),
    )?;
    let health = ContributionKind::HealthTax;
    let health_tax = estimate_contribution(
        &params.contributions,
        health,
        with_travel(treatment.health_tax),
        input.deduct.applies(health),
    )?;

    let total_deductions = add(
        add(income_tax.estimated_tax, national_insurance.amount)?,
        health_tax.amount,
    )?;
    let net = gross
        .0
        .checked_sub(total_deductions.0)
        .ok_or(RulesError::OutOfRange)?;
    Ok(NetEstimate {
        hours_gross: input.hours_gross,
        bonuses: input.bonuses,
        travel,
        gross,
        taxable_income,
        income_tax,
        national_insurance,
        health_tax,
        total_deductions,
        net: Agorot(net),
        unverified_params: params.unverified(),
    })
}

/// Monthly convenience: resolves the parameters in force on `month_date`
/// (any date in the month) and estimates the net.
///
/// # Errors
///
/// As [`MonthlyNetParams::resolve`] and [`estimate_net`].
pub fn estimate_monthly_net(
    params: &ParamsFile,
    month_date: Date,
    input: &NetInput,
) -> Result<NetEstimate, RulesError> {
    estimate_net(&MonthlyNetParams::resolve(params, month_date)?, input)
}

fn add(a: Agorot, b: Agorot) -> Result<Agorot, RulesError> {
    a.0.checked_add(b.0)
        .map(Agorot)
        .ok_or(RulesError::OutOfRange)
}

/// `numerator / denominator` rounded half up, for a non-negative numerator.
fn round_half_up(numerator: i128, denominator: i128) -> Result<i64, RulesError> {
    let q = (numerator + denominator / 2) / denominator;
    i64::try_from(q).map_err(|_| RulesError::OutOfRange)
}
