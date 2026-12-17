//! Annual-liability **estimate** (T3.4, D5): the tax on the year's total
//! taxable income with the annual brackets, shown apart from the sum of the
//! monthly withholdings. Pure: no I/O, no clock. An estimate (הערכה), never
//! tax advice and never a tax return.
//!
//! Model (rule 4):
//!
//! 1. **Annual parameters** (Established, `params/<year>.json`, group
//!    `income_tax`: `brackets_annual`, `surtax_threshold_annual`,
//!    `credit_point_value_annual`), resolved by the caller with
//!    [`IncomeTaxParams::resolve`] and [`TaxPeriod::Annual`] on a date in the
//!    year (use the last month's date so a mid-year change is seen).
//! 2. **Liability** = [`estimate_income_tax`] on the sum of the months'
//!    taxable income, with the credit points applied once at the annual
//!    value. Inference: the owner is a resident for the whole year, so the
//!    full annual credit applies even when fewer than 12 months are given;
//!    one point count for the year (the owner's current count).
//! 3. **Withheld** = the sum of the months' income tax withheld, from
//!    whichever monthly model the caller used (combined estimate,
//!    per-employer comparison, or payslip amounts).
//! 4. **Difference** = liability − withheld: positive is an estimated
//!    balance due, negative an estimated refund. Exact (no rounding beyond
//!    the liability's own, documented in `tax.rs`).
//!
//! Scope: income tax only. Bituach Leumi and health tax are not
//! reconciled here (Inference: they are charged per month on the month's
//! income).

use serde::Serialize;

use crate::error::RulesError;
use crate::money::Agorot;
use crate::tax::{
    CreditPoints, IncomeTaxEstimate, IncomeTaxParams, TaxPeriod, estimate_income_tax,
};

/// The months of a tax year at most.
const MONTHS_IN_YEAR: usize = 12;

/// One month's taxable income and income tax withheld.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct MonthTaxRecord {
    pub taxable_income: Agorot,
    pub income_tax_withheld: Agorot,
}

/// Whether the year ends with a refund, a balance due, or even.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AnnualOutcome {
    /// Withheld more than the estimated liability.
    ExpectedRefund,
    /// Withheld less than the estimated liability.
    BalanceDue,
    Even,
}

/// An annual-liability **estimate** (הערכה), apart from the withholding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AnnualLiabilityEstimate {
    /// Number of months given.
    pub months: u32,
    /// The liability on the year's total (annual brackets, credits once).
    pub liability: IncomeTaxEstimate,
    /// Sum of the months' withholdings.
    pub withheld: Agorot,
    /// `liability.estimated_tax − withheld`: > 0 balance due, < 0 refund.
    pub difference: Agorot,
    pub outcome: AnnualOutcome,
    pub unverified_params: Vec<String>,
}

/// Estimates the year's income-tax liability and compares it with the
/// months' withholdings.
///
/// # Errors
///
/// [`RulesError::BadParameter`] if `params` are not annual;
/// [`RulesError::InvalidPeriod`] for more than 12 months;
/// [`RulesError::NegativeIncome`] / [`RulesError::NegativeAmount`] for a
/// negative month; [`RulesError::OutOfRange`] on overflow.
pub fn estimate_annual_liability(
    params: &IncomeTaxParams,
    credit_points: CreditPoints,
    months: &[MonthTaxRecord],
) -> Result<AnnualLiabilityEstimate, RulesError> {
    if params.period != TaxPeriod::Annual {
        return Err(RulesError::BadParameter {
            path: "income_tax.brackets_annual".to_owned(),
        });
    }
    if months.len() > MONTHS_IN_YEAR {
        return Err(RulesError::InvalidPeriod);
    }
    let mut income = Agorot(0);
    let mut withheld = Agorot(0);
    for m in months {
        if m.taxable_income.0 < 0 {
            return Err(RulesError::NegativeIncome);
        }
        if m.income_tax_withheld.0 < 0 {
            return Err(RulesError::NegativeAmount("income_tax_withheld"));
        }
        income = add(income, m.taxable_income)?;
        withheld = add(withheld, m.income_tax_withheld)?;
    }
    let liability = estimate_income_tax(params, income, credit_points)?;
    let difference = liability
        .estimated_tax
        .0
        .checked_sub(withheld.0)
        .ok_or(RulesError::OutOfRange)?;
    let outcome = match difference.signum() {
        1 => AnnualOutcome::BalanceDue,
        -1 => AnnualOutcome::ExpectedRefund,
        _ => AnnualOutcome::Even,
    };
    Ok(AnnualLiabilityEstimate {
        months: u32::try_from(months.len()).map_err(|_| RulesError::OutOfRange)?,
        unverified_params: liability.unverified_params.clone(),
        liability,
        withheld,
        difference: Agorot(difference),
        outcome,
    })
}

fn add(a: Agorot, b: Agorot) -> Result<Agorot, RulesError> {
    a.0.checked_add(b.0)
        .map(Agorot)
        .ok_or(RulesError::OutOfRange)
}
