//! The legal minimum wage in force on a date, read from `crates/rules/params` (rule 3: no
//! amount in this crate). Used only to warn when an hourly rate is below it.
//!
//! The hourly figure is `minimum_wage.hourly_182` (the hourly minimum for the standard
//! 42-hour week). Inference: the stricter of the two published hourly figures, so the
//! warning errs towards showing.

use std::sync::OnceLock;

use jiff::civil::Date;
use serde::Serialize;
use shift_rules::{ParamEntry, ParamsFile};

use crate::time::{format_date, parse_date};

/// Minimum wage in force on a date.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MinimumWage {
    pub date: String,
    pub effective_from: String,
    pub hourly_agorot: i64,
    pub monthly_agorot: Option<i64>,
    pub params_version: String,
}

fn params() -> Option<&'static ParamsFile> {
    static PARAMS: OnceLock<Option<ParamsFile>> = OnceLock::new();
    PARAMS
        .get_or_init(|| match shift_rules::params_2026() {
            Ok(p) => Some(p),
            Err(err) => {
                tracing::error!(error = ?err, "parameters failed to load");
                None
            }
        })
        .as_ref()
}

/// The entry of `group.name` in force on `date`: the latest `effective_from <= date`.
fn in_force<'p>(p: &'p ParamsFile, name: &str, date: Date) -> Option<&'p ParamEntry> {
    p.entries("minimum_wage", name)?
        .iter()
        .filter(|e| {
            e.effective_from
                .as_deref()
                .and_then(parse_date)
                .is_some_and(|from| from <= date)
        })
        .max_by_key(|e| e.effective_from.clone())
}

/// Minimum wage on `date`, or `None` when the parameters hold no figure for it.
#[must_use]
pub fn on(date: Date) -> Option<MinimumWage> {
    let p = params()?;
    let hourly = in_force(p, "hourly_182", date)?;
    let monthly = in_force(p, "monthly", date).and_then(|e| e.value_agorot().ok());
    Some(MinimumWage {
        date: format_date(date),
        effective_from: hourly.effective_from.clone()?,
        hourly_agorot: hourly.value_agorot().ok()?.0,
        monthly_agorot: monthly.map(|a| a.0),
        params_version: p.meta.version.clone(),
    })
}

/// True when `hourly_rate_agorot` is below the hourly minimum in force on `date`.
#[must_use]
pub fn is_below(hourly_rate_agorot: i64, date: Date) -> bool {
    on(date).is_some_and(|m| hourly_rate_agorot < m.hourly_agorot)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_entry_in_force() {
        let before = on(parse_date("2026-03-31").unwrap()).unwrap();
        let after = on(parse_date("2026-04-01").unwrap()).unwrap();
        assert!(before.effective_from < after.effective_from);
        assert!(before.hourly_agorot < after.hourly_agorot);
        assert!(after.monthly_agorot.is_some());
        assert!(on(parse_date("1990-01-01").unwrap()).is_none());
        assert!(is_below(
            after.hourly_agorot - 1,
            parse_date("2026-04-01").unwrap()
        ));
        assert!(!is_below(
            after.hourly_agorot,
            parse_date("2026-04-01").unwrap()
        ));
    }
}
