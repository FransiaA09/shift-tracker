//! Errors of the hours engine and the gross totals.

use std::fmt;

/// Why a shift input was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShiftProblem {
    /// `end_utc` is not after `start_utc`.
    EndNotAfterStart,
    /// `break_minutes` is negative.
    NegativeBreak,
    /// The break is longer than the shift (after flooring to whole minutes).
    BreakLongerThanShift,
    /// `pay_adjustment_bp` is below -100 %.
    AdjustmentBelowMinus100,
    /// Longer than the engine's sanity bound ([`crate::MAX_SHIFT_MINUTES`]).
    TooLong,
    /// An instant outside the supported range.
    OutOfRange,
}

/// An error of the hours engine or the totals. Every variant is an input
/// or parameter-file problem; the engine itself does no I/O.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RulesError {
    /// The time-zone name is not in the bundled tz database.
    UnknownTimeZone(String),
    /// Shift number `index` (position in the input slice) is invalid.
    InvalidShift { index: usize, problem: ShiftProblem },
    /// Shift number `index` names a workplace that is not in the input.
    UnknownWorkplace { index: usize, workplace_id: i64 },
    /// Two workplaces share an id.
    DuplicateWorkplace(i64),
    /// A workplace's configuration is inconsistent.
    InvalidWorkplace {
        workplace_id: i64,
        reason: &'static str,
    },
    /// No entry of `path` is in force on `date`.
    MissingParameter { path: String, date: String },
    /// The entry of `path` does not have the expected shape.
    BadParameter { path: String },
    /// `from` is after `to`.
    InvalidPeriod,
    /// A date or amount left the supported range.
    OutOfRange,
    /// A taxable income below zero was given to the tax estimate.
    NegativeIncome,
    /// A money input that must not be negative is (the field name).
    NegativeAmount(&'static str),
}

impl fmt::Display for RulesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownTimeZone(n) => write!(f, "unknown time zone {n:?}"),
            Self::InvalidShift { index, problem } => write!(f, "shift {index}: {problem:?}"),
            Self::UnknownWorkplace {
                index,
                workplace_id,
            } => write!(f, "shift {index}: unknown workplace {workplace_id}"),
            Self::DuplicateWorkplace(id) => write!(f, "workplace {id} given twice"),
            Self::InvalidWorkplace {
                workplace_id,
                reason,
            } => write!(f, "workplace {workplace_id}: {reason}"),
            Self::MissingParameter { path, date } => {
                write!(f, "no entry of {path} in force on {date}")
            }
            Self::BadParameter { path } => write!(f, "parameter {path} has an unexpected shape"),
            Self::InvalidPeriod => f.write_str("period start is after its end"),
            Self::OutOfRange => f.write_str("value out of the supported range"),
            Self::NegativeIncome => f.write_str("taxable income is negative"),
            Self::NegativeAmount(field) => write!(f, "{field} is negative"),
        }
    }
}

impl std::error::Error for RulesError {}
