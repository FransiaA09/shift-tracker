//! Integer unit types and the exact shekel-string to agorot conversion.
//!
//! Rounding: none. [`parse_shekels`] is exact; an input that cannot be
//! represented in whole agorot (more than two decimal places) is rejected,
//! never rounded.

use std::fmt;

use serde::Serialize;

/// An amount of money in agorot (1 shekel = 100 agorot).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize)]
#[serde(transparent)]
pub struct Agorot(pub i64);

/// A duration in whole minutes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize)]
#[serde(transparent)]
pub struct Minutes(pub i64);

/// A rate in basis points: 1 % = 100 bp, so 1.04 % = 104 and 125 % = 12 500.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize)]
#[serde(transparent)]
pub struct RateBp(pub u32);

/// Whether a parsed amount may be negative.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sign {
    /// Thresholds, ceilings, rates of pay: a leading `-` is rejected.
    NonNegative,
    /// Corrections and revisions: a leading `-` is accepted.
    AllowNegative,
}

/// Why a shekel string was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AmountError {
    /// The string is empty (or only a sign).
    Empty,
    /// A `-` was given where [`Sign::NonNegative`] was required.
    NegativeNotAllowed,
    /// A character other than ASCII digits, one leading `-` and one `.`.
    InvalidCharacter,
    /// No digit before the decimal point (`".5"`) or none after it (`"5."`).
    MissingDigits,
    /// More than two decimal places: not representable in whole agorot.
    TooManyDecimals,
    /// The amount does not fit in `i64` agorot.
    Overflow,
}

impl fmt::Display for AmountError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Empty => "empty amount",
            Self::NegativeNotAllowed => "negative amount not allowed here",
            Self::InvalidCharacter => "amount must be ASCII digits with at most one '.'",
            Self::MissingDigits => "amount needs digits on both sides of '.'",
            Self::TooManyDecimals => "amount has more than two decimal places",
            Self::Overflow => "amount does not fit in i64 agorot",
        };
        f.write_str(text)
    }
}

impl std::error::Error for AmountError {}

/// Converts a shekel decimal string to integer agorot, exactly.
///
/// Grammar: `-?[0-9]+(\.[0-9]{1,2})?`. No whitespace, no `+`, no thousands
/// separator, no exponent. `"34.3"` means 34.30 shekels (3 430 agorot).
///
/// # Errors
///
/// Returns an [`AmountError`] for any input outside the grammar, for a
/// negative amount under [`Sign::NonNegative`], or on `i64` overflow.
pub fn parse_shekels(text: &str, sign: Sign) -> Result<Agorot, AmountError> {
    let (negative, body) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    if body.is_empty() {
        return Err(AmountError::Empty);
    }
    if negative && sign == Sign::NonNegative {
        return Err(AmountError::NegativeNotAllowed);
    }

    let (whole, fraction) = match body.split_once('.') {
        Some((w, f)) => (w, Some(f)),
        None => (body, None),
    };
    if !whole.bytes().all(|b| b.is_ascii_digit())
        || !fraction.is_none_or(|f| f.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(AmountError::InvalidCharacter);
    }
    if whole.is_empty() || fraction.is_some_and(str::is_empty) {
        return Err(AmountError::MissingDigits);
    }

    let mut agorot: i64 = 0;
    for b in whole.bytes() {
        agorot = agorot
            .checked_mul(10)
            .and_then(|a| a.checked_add(i64::from(b - b'0')))
            .ok_or(AmountError::Overflow)?;
    }
    agorot = agorot.checked_mul(100).ok_or(AmountError::Overflow)?;

    // Fraction: one digit is tenths of a shekel (×10 agorot), two digits are
    // agorot. A third digit is a sub-agora amount and is rejected, not rounded.
    let fraction_agorot = match fraction.map(str::as_bytes) {
        None => 0,
        Some([tenths]) => i64::from(tenths - b'0') * 10,
        Some([tenths, hundredths]) => i64::from(tenths - b'0') * 10 + i64::from(hundredths - b'0'),
        Some(_) => return Err(AmountError::TooManyDecimals),
    };
    agorot = agorot
        .checked_add(fraction_agorot)
        .ok_or(AmountError::Overflow)?;

    if negative {
        agorot = agorot.checked_neg().ok_or(AmountError::Overflow)?;
    }
    Ok(Agorot(agorot))
}

#[cfg(test)]
mod tests {
    use super::{Agorot, AmountError, Sign, parse_shekels};

    fn ok(text: &str) -> i64 {
        match parse_shekels(text, Sign::NonNegative) {
            Ok(Agorot(a)) => a,
            Err(e) => panic!("{text:?} should parse, got {e}"),
        }
    }

    fn err(text: &str, sign: Sign) -> AmountError {
        match parse_shekels(text, sign) {
            Ok(a) => panic!("{text:?} should be rejected, got {a:?}"),
            Err(e) => e,
        }
    }

    #[test]
    fn accepts_values_from_the_2026_params_file() {
        let table: &[(&str, i64)] = &[
            ("7010", 701_000),
            ("34.32", 3_432),
            ("6443.85", 644_385),
            ("35.40", 3_540),
            ("22.60", 2_260),
            ("451.50", 45_150),
            ("721560", 72_156_000),
        ];
        for &(text, expected) in table {
            assert_eq!(ok(text), expected, "{text}");
        }
    }

    #[test]
    fn edge_cases() {
        let table: &[(&str, i64)] = &[
            ("0", 0),
            ("0.00", 0),
            ("0.01", 1),
            ("0.1", 10),
            ("34.3", 3_430),
            ("007", 700),
            ("92233720368547758.07", i64::MAX),
        ];
        for &(text, expected) in table {
            assert_eq!(ok(text), expected, "{text}");
        }
    }

    #[test]
    fn negative_only_when_allowed() {
        assert_eq!(
            err("-1", Sign::NonNegative),
            AmountError::NegativeNotAllowed
        );
        assert_eq!(
            err("-0.01", Sign::NonNegative),
            AmountError::NegativeNotAllowed
        );
        assert_eq!(
            parse_shekels("-12.50", Sign::AllowNegative),
            Ok(Agorot(-1_250))
        );
        assert_eq!(
            parse_shekels("-92233720368547758.07", Sign::AllowNegative),
            Ok(Agorot(-i64::MAX))
        );
    }

    #[test]
    fn rejects_malformed_input() {
        let s = Sign::AllowNegative;
        assert_eq!(err("1.234", s), AmountError::TooManyDecimals);
        assert_eq!(err("0.001", s), AmountError::TooManyDecimals);
        assert_eq!(err("", s), AmountError::Empty);
        assert_eq!(err("-", s), AmountError::Empty);
        assert_eq!(err(".5", s), AmountError::MissingDigits);
        assert_eq!(err("5.", s), AmountError::MissingDigits);
        for bad in [
            "1.2.3", " 1", "1 ", "+1", "1,000", "1e3", "--1", "1-", "١٢", "NaN", "inf",
        ] {
            assert_eq!(err(bad, s), AmountError::InvalidCharacter, "{bad:?}");
        }
    }

    #[test]
    fn rejects_overflow() {
        let s = Sign::AllowNegative;
        assert_eq!(err("92233720368547758.08", s), AmountError::Overflow);
        assert_eq!(err("92233720368547759", s), AmountError::Overflow);
        assert_eq!(err("99999999999999999999999", s), AmountError::Overflow);
    }
}
