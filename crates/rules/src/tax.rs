//! Income-tax **estimate** (T3.1): progressive brackets, surtax (מס יסף)
//! and credit points (נקודות זיכוי) for employment income. Pure: no I/O,
//! no clock. Every figure is an estimate (הערכה), never tax advice.
//!
//! Model (each step labelled per rule 4):
//!
//! 1. **Parameters** (Established, `params/<year>.json`, group
//!    `income_tax`): brackets, surtax threshold and rate, and the value of one
//!    credit point are read for the period (month or year) in force on the
//!    given date: the last entry with `effective_from <= date` and no
//!    `effective_to` before it. Nothing is hard-coded here (rule 3).
//! 2. **Brackets are continuous** (Inference): the file stores each bracket's
//!    upper bound in whole shekels ("up to 7,010"; the Tax Authority prints
//!    the next one as "from 7,011"). The engine taxes the part of income up
//!    to and including the bound at that bracket's rate and every agora above
//!    it at the next rate. The printed "+1 shekel" is a whole-shekel display
//!    convention; the difference at an edge is below one agora of tax.
//! 3. **Surtax** (Established: Income Tax Ordinance s.121B, booklet): the
//!    surtax rate applies to the part of taxable income above the surtax
//!    threshold, on top of the bracket tax.
//! 4. **Credit points** (Established: s.33A, booklet): the credit is points
//!    × value of one point for the period. The caller supplies the count
//!    (the owner enters it); the engine never assumes one. Points are
//!    integer hundredths ([`CreditPoints`]), so 2.25 points = 225.
//! 5. **Floor** (Established: a credit only reduces tax): tax after credits
//!    is never negative; an unused credit is lost for that period (it is
//!    not refunded or carried here; the annual estimate in T3.4 handles the
//!    year as a whole).
//!
//! **Rounding** (engine decision, three steps, all half up to the agora):
//! - bracket tax: the exact sum over brackets of `slice agorot × rate bp`
//!   (in 1/10 000 agora) is rounded once;
//! - surtax: `excess agorot × rate bp` is rounded once;
//! - credit value: `point value agorot × points hundredths / 100` is rounded
//!   once;
//! - tax = max(0, bracket tax + surtax − credit value), exact in agorot.
//!
//! So the shown components always add up to the shown tax. Each rounding is
//! monotone, so the tax never falls as income rises.

use serde::Serialize;
use serde_json::Value;

use crate::error::RulesError;
use crate::money::{Agorot, AmountError, RateBp, Sign, parse_shekels};
use crate::params::{ParamEntry, ParamsFile};
use crate::worktime::Resolver;
use jiff::civil::Date;

/// Basis points in 100 %.
const BP_PER_UNIT: i128 = 10_000;
/// Hundredths of a credit point in one point.
const HUNDREDTHS: i128 = 100;

/// The length of the tax period whose parameters are used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TaxPeriod {
    /// One month of salary: the monthly brackets, monthly surtax threshold
    /// and monthly credit-point value (employer withholding view).
    Monthly,
    /// A tax year: the annual brackets, annual threshold and annual
    /// credit-point value (annual-liability view, T3.4).
    Annual,
}

/// A count of credit points in integer hundredths: 2.25 points = 225.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize)]
#[serde(transparent)]
pub struct CreditPoints(pub u32);

impl CreditPoints {
    /// Points from hundredths (225 = 2.25 points).
    #[must_use]
    pub const fn from_hundredths(hundredths: u32) -> Self {
        Self(hundredths)
    }

    /// Parses a decimal string with at most two decimals (`"2.25"`,
    /// `"2.5"`, `"3"`), exactly; never rounds.
    ///
    /// # Errors
    ///
    /// An [`AmountError`] for a negative, malformed or too precise value, or
    /// one that does not fit in `u32` hundredths.
    pub fn parse(text: &str) -> Result<Self, AmountError> {
        // Same grammar as a shekel amount: two decimals = hundredths.
        let Agorot(hundredths) = parse_shekels(text, Sign::NonNegative)?;
        u32::try_from(hundredths)
            .map(Self)
            .map_err(|_| AmountError::Overflow)
    }
}

/// One bracket: income up to and including `up_to` (none = no upper bound)
/// is taxed at `rate_bp`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct TaxBracket {
    pub up_to: Option<Agorot>,
    pub rate_bp: RateBp,
}

/// The income-tax parameters of one period, read from the params file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IncomeTaxParams {
    pub period: TaxPeriod,
    /// Ordered by `up_to`; only the last has no upper bound.
    pub brackets: Vec<TaxBracket>,
    /// Surtax applies to income above this amount.
    pub surtax_threshold: Agorot,
    pub surtax_rate_bp: RateBp,
    /// Value of one credit point for the period.
    pub credit_point_value: Agorot,
    /// Parameter paths read whose entry is not `verified`.
    pub unverified: Vec<String>,
}

impl IncomeTaxParams {
    /// Reads the parameters of `period` in force on `date` (for a month,
    /// any date in it; for a year, any date in it).
    ///
    /// # Errors
    ///
    /// [`RulesError::MissingParameter`] if no entry is in force;
    /// [`RulesError::BadParameter`] if an entry has the wrong shape or the
    /// brackets are not strictly increasing with an open last bracket.
    pub fn resolve(params: &ParamsFile, date: Date, period: TaxPeriod) -> Result<Self, RulesError> {
        const G: &str = "income_tax";
        let (brackets_name, threshold_name, point_name) = match period {
            TaxPeriod::Monthly => (
                "brackets_monthly",
                "surtax_threshold_monthly",
                "credit_point_value_monthly",
            ),
            TaxPeriod::Annual => (
                "brackets_annual",
                "surtax_threshold_annual",
                "credit_point_value_annual",
            ),
        };
        let mut r = Resolver {
            params,
            date: date.to_string(),
            unverified: Vec::new(),
        };
        let brackets = read_brackets(r.entry(G, brackets_name)?)
            .ok_or_else(|| Resolver::bad(G, brackets_name))?;
        let surtax_threshold =
            money(r.entry(G, threshold_name)?).ok_or_else(|| Resolver::bad(G, threshold_name))?;
        let credit_point_value =
            money(r.entry(G, point_name)?).ok_or_else(|| Resolver::bad(G, point_name))?;
        let surtax_rate_bp = r.bp(G, "surtax_rate_bp", None)?;
        Ok(Self {
            period,
            brackets,
            surtax_threshold,
            surtax_rate_bp,
            credit_point_value,
            unverified: r.unverified,
        })
    }
}

fn money(entry: &ParamEntry) -> Option<Agorot> {
    entry.value_agorot().ok()
}

/// Brackets from `[{ "up_to_ils": "7010" | null, "rate_bp": 1000 }, ...]`.
/// Valid only if bounds strictly increase and only the last is open.
fn read_brackets(entry: &ParamEntry) -> Option<Vec<TaxBracket>> {
    let items = entry.value.as_array()?;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let up_to = match item.get("up_to_ils")? {
            Value::Null => None,
            Value::String(s) => Some(parse_shekels(s, Sign::NonNegative).ok()?),
            _ => return None,
        };
        let rate = u32::try_from(item.get("rate_bp")?.as_u64()?).ok()?;
        out.push(TaxBracket {
            up_to,
            rate_bp: RateBp(rate),
        });
    }
    brackets_valid(&out).then_some(out)
}

fn brackets_valid(brackets: &[TaxBracket]) -> bool {
    let Some((last, rest)) = brackets.split_last() else {
        return false;
    };
    if last.up_to.is_some() {
        return false;
    }
    let mut previous = Agorot(0);
    for b in rest {
        match b.up_to {
            Some(bound) if bound > previous => previous = bound,
            _ => return false,
        }
    }
    true
}

/// An income-tax **estimate** (הערכה) for one period. Not tax advice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IncomeTaxEstimate {
    pub period: TaxPeriod,
    /// The taxable income the estimate was computed on.
    pub taxable_income: Agorot,
    /// Tax from the brackets, rounded once (half up).
    pub bracket_tax: Agorot,
    /// Surtax on income above the threshold, rounded once (half up).
    pub surtax: Agorot,
    /// `bracket_tax + surtax`.
    pub tax_before_credits: Agorot,
    pub credit_points: CreditPoints,
    /// `credit_points × credit_point_value`, rounded once (half up).
    pub credit_value: Agorot,
    /// The part of `credit_value` actually used (at most the tax).
    pub credit_used: Agorot,
    /// Estimated tax: `max(0, tax_before_credits − credit_value)`.
    pub estimated_tax: Agorot,
    /// Rate of the bracket that holds the last agora of income (the first
    /// bracket for zero income), plus the surtax rate if income is above
    /// the threshold; before credits.
    pub marginal_rate_bp: RateBp,
    /// Parameter paths used whose entry is not `verified`.
    pub unverified_params: Vec<String>,
}

/// Estimates income tax on `taxable_income` for the period of `params`,
/// with `credit_points` applied once. T3.4 calls this once on the combined
/// income of all workplaces (D5).
///
/// # Errors
///
/// [`RulesError::NegativeIncome`] for a negative income;
/// [`RulesError::BadParameter`] for malformed brackets;
/// [`RulesError::OutOfRange`] if a result does not fit in `i64` agorot.
pub fn estimate_income_tax(
    params: &IncomeTaxParams,
    taxable_income: Agorot,
    credit_points: CreditPoints,
) -> Result<IncomeTaxEstimate, RulesError> {
    if taxable_income.0 < 0 {
        return Err(RulesError::NegativeIncome);
    }
    if !brackets_valid(&params.brackets) {
        return Err(RulesError::BadParameter {
            path: "income_tax.brackets".to_owned(),
        });
    }
    let income = i128::from(taxable_income.0);

    // Bracket tax, exact in 1/10 000 agora, then rounded once.
    let mut exact: i128 = 0;
    let mut lower: i128 = 0;
    let mut bracket_rate = RateBp(0);
    for b in &params.brackets {
        let upper = b.up_to.map_or(i128::MAX, |a| i128::from(a.0));
        if income > lower {
            let slice = income.min(upper) - lower;
            exact += slice * i128::from(b.rate_bp.0);
            bracket_rate = b.rate_bp;
        }
        if income <= upper {
            break;
        }
        lower = upper;
    }
    let bracket_tax = round_half_up(exact, BP_PER_UNIT)?;

    // Surtax on the excess over the threshold, rounded once.
    let threshold = i128::from(params.surtax_threshold.0);
    let above = income > threshold;
    let excess = (income - threshold).max(0);
    let surtax = round_half_up(excess * i128::from(params.surtax_rate_bp.0), BP_PER_UNIT)?;

    // Credit value, rounded once.
    let credit_value = round_half_up(
        i128::from(params.credit_point_value.0) * i128::from(credit_points.0),
        HUNDREDTHS,
    )?;

    let tax_before_credits = bracket_tax
        .checked_add(surtax)
        .ok_or(RulesError::OutOfRange)?;
    let estimated_tax = (tax_before_credits - credit_value).max(0);
    let marginal = if above {
        bracket_rate.0.saturating_add(params.surtax_rate_bp.0)
    } else {
        bracket_rate.0
    };
    // Zero income has no last agora: report the first bracket's rate.
    let marginal = if income == 0 {
        params.brackets.first().map_or(0, |b| b.rate_bp.0)
    } else {
        marginal
    };

    Ok(IncomeTaxEstimate {
        period: params.period,
        taxable_income,
        bracket_tax: Agorot(bracket_tax),
        surtax: Agorot(surtax),
        tax_before_credits: Agorot(tax_before_credits),
        credit_points,
        credit_value: Agorot(credit_value),
        credit_used: Agorot(tax_before_credits - estimated_tax),
        estimated_tax: Agorot(estimated_tax),
        marginal_rate_bp: RateBp(marginal),
        unverified_params: params.unverified.clone(),
    })
}

/// Monthly convenience: resolves the monthly parameters in force on
/// `month_date` (any date in the month) and estimates the tax.
///
/// # Errors
///
/// As [`IncomeTaxParams::resolve`] and [`estimate_income_tax`].
pub fn estimate_monthly_income_tax(
    params: &ParamsFile,
    month_date: Date,
    taxable_income: Agorot,
    credit_points: CreditPoints,
) -> Result<IncomeTaxEstimate, RulesError> {
    let p = IncomeTaxParams::resolve(params, month_date, TaxPeriod::Monthly)?;
    estimate_income_tax(&p, taxable_income, credit_points)
}

/// `numerator / denominator` rounded half up, for a non-negative numerator.
fn round_half_up(numerator: i128, denominator: i128) -> Result<i64, RulesError> {
    let q = (numerator + denominator / 2) / denominator;
    i64::try_from(q).map_err(|_| RulesError::OutOfRange)
}

#[cfg(test)]
mod tests {
    use super::round_half_up;

    #[test]
    fn rounds_half_up() {
        assert_eq!(round_half_up(4_999, 10_000), Ok(0));
        assert_eq!(round_half_up(5_000, 10_000), Ok(1));
        assert_eq!(round_half_up(15_000, 10_000), Ok(2));
        assert_eq!(round_half_up(49, 100), Ok(0));
        assert_eq!(round_half_up(50, 100), Ok(1));
    }
}
