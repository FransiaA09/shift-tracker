//! Typed model and pure loader for `params/<year>.json`.
//!
//! The loader takes the JSON text; it never opens a file. The 2026 file is
//! embedded at compile time ([`params_2026`]).
//!
//! On load, [`load_params`] enforces rule 3 and the file format note:
//! - every entry has a `source_url` key (a missing key is a parse error);
//! - a `verified` entry has a non-empty `source_url`, `source_type` =
//!   `primary`, an ISO `verified_at` and an ISO `effective_from`;
//! - money is a shekel decimal string with at most two decimals (converted
//!   exactly to agorot) and never a JSON number; no JSON number anywhere in
//!   `parameters` is a float;
//! - entries of one parameter are ordered by `effective_from`;
//! - an entry in `conflict` status names an open conflict;
//! - a resolved conflict carries `resolved_at`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::money::{Agorot, AmountError, Sign, parse_shekels};

/// The embedded 2026 parameter file.
const PARAMS_2026_JSON: &str = include_str!("../params/2026.json");

/// Verification status of one parameter entry (rule 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ParamStatus {
    /// A primary source was opened and shows the value.
    Verified,
    /// Only secondary sources show the value.
    SecondaryOnly,
    /// Not confirmed; the app shows an "unverified" banner.
    ToVerify,
    /// Sources disagree; see the file's `conflicts` array.
    Conflict,
}

/// Rank of the cited source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceType {
    /// Law text, Israel Tax Authority, Bituach Leumi, Ministry of Labor, Kol Zchut.
    Primary,
    /// Big-4, law firms, press: corroboration only.
    Secondary,
}

/// Status of a recorded conflict between sources (rule 10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictStatus {
    /// Waiting for the owner's decision.
    Open,
    /// Decided by the owner (see `resolved_by`, `resolved_at`).
    Resolved,
}

/// Top-level `meta` block.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ParamsMeta {
    /// Tax year the file covers.
    pub year: i32,
    /// File version, stored in `month_snapshot.params_version`.
    pub version: String,
    /// Remaining metadata, kept verbatim.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// One dated value of a parameter. A parameter is an array of these,
/// ordered by `effective_from`; a mid-year change is a later entry.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ParamEntry {
    /// Raw value: shekel string, integer, boolean, object, array or null.
    /// Typed accessors (for example [`ParamEntry::value_agorot`]) interpret it.
    pub value: Value,
    /// Unit, for example `ILS_per_month`, `basis_points`, `minutes`.
    pub unit: String,
    /// ISO date from which the entry applies; null only while unverified.
    pub effective_from: Option<String>,
    /// ISO date after which the entry no longer applies, if superseded.
    #[serde(default)]
    pub effective_to: Option<String>,
    pub status: ParamStatus,
    /// The key is mandatory (rule 3); the value is null only for `to_verify`.
    #[serde(deserialize_with = "required_nullable")]
    pub source_url: Option<String>,
    pub source_type: Option<SourceType>,
    #[serde(default)]
    pub source_title: Option<String>,
    /// ISO date the source was opened.
    pub verified_at: Option<String>,
    #[serde(default)]
    pub corroborated_by: Vec<String>,
    #[serde(default)]
    pub notes: Option<String>,
    /// Other keys (for example `decision`, `editable_per_workplace`), verbatim.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// One source cited in a conflict.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ConflictSource {
    pub url: String,
    pub value: Value,
}

/// An entry of the top-level `conflicts` array.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Conflict {
    pub id: String,
    /// The parameter path(s) concerned, free text starting with `group.name`.
    pub parameter: String,
    pub sources: Vec<ConflictSource>,
    pub impact: String,
    pub proposed_resolution: String,
    pub status: ConflictStatus,
    #[serde(default)]
    pub resolution: Option<String>,
    #[serde(default)]
    pub resolved_by: Option<String>,
    #[serde(default)]
    pub resolved_at: Option<String>,
}

/// A whole parameter file.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ParamsFile {
    pub meta: ParamsMeta,
    /// `group -> name -> entries`, for example `income_tax.brackets_monthly`.
    pub parameters: BTreeMap<String, BTreeMap<String, Vec<ParamEntry>>>,
    pub conflicts: Vec<Conflict>,
}

/// A parameter entry whose status is not `verified`: input for the
/// "unverified" banner and the deploy gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnverifiedEntry<'a> {
    pub group: &'a str,
    pub name: &'a str,
    /// Position of the entry in the parameter's array.
    pub index: usize,
    pub status: ParamStatus,
    pub effective_from: Option<&'a str>,
}

/// What is wrong with an entry or conflict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    VerifiedWithoutSourceUrl,
    VerifiedWithoutPrimarySource,
    VerifiedWithoutVerifiedAt,
    VerifiedWithoutEffectiveFrom,
    SecondaryOnlyWithoutSourceUrl,
    BadDate(String),
    BadMoney(String, AmountError),
    MoneyNotAString,
    FloatNumber,
    EntriesOutOfOrder,
    ConflictStatusWithoutOpenConflict,
    ResolvedConflictWithoutDate,
    DuplicateConflictId,
}

/// One rule violation, located by a dotted path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    /// For example `income_tax.brackets_monthly[0].value[2].up_to_ils`.
    pub path: String,
    pub problem: Problem,
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {:?}", self.path, self.problem)
    }
}

/// Why a parameter file could not be loaded.
#[derive(Debug)]
pub enum LoadError {
    /// Not valid JSON, or a required key or enum value is missing or wrong.
    Json(serde_json::Error),
    /// Parsed, but breaks rule 3 or the format note.
    Invalid(Vec<Violation>),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(e) => write!(f, "parameter file is not valid: {e}"),
            Self::Invalid(v) => {
                write!(f, "parameter file breaks {} rule(s):", v.len())?;
                for violation in v {
                    write!(f, " [{violation}]")?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for LoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Json(e) => Some(e),
            Self::Invalid(_) => None,
        }
    }
}

/// Parses and validates a parameter file from its JSON text. Pure.
///
/// # Errors
///
/// [`LoadError::Json`] if the text does not match the model (including a
/// missing `source_url` key or an unknown status); [`LoadError::Invalid`]
/// with every violation found otherwise.
pub fn load_params(json: &str) -> Result<ParamsFile, LoadError> {
    let file: ParamsFile = serde_json::from_str(json).map_err(LoadError::Json)?;
    let violations = file.validate();
    if violations.is_empty() {
        Ok(file)
    } else {
        Err(LoadError::Invalid(violations))
    }
}

/// The embedded 2026 parameter file, parsed and validated.
///
/// # Errors
///
/// As [`load_params`]; the crate's tests guarantee it succeeds.
pub fn params_2026() -> Result<ParamsFile, LoadError> {
    load_params(PARAMS_2026_JSON)
}

impl ParamsFile {
    /// The entries of `group.name`, ordered by `effective_from`.
    #[must_use]
    pub fn entries(&self, group: &str, name: &str) -> Option<&[ParamEntry]> {
        self.parameters
            .get(group)
            .and_then(|g| g.get(name))
            .map(Vec::as_slice)
    }

    /// Every entry with its `group`, `name` and index.
    pub fn iter_entries(&self) -> impl Iterator<Item = (&str, &str, usize, &ParamEntry)> {
        self.parameters.iter().flat_map(|(group, names)| {
            names.iter().flat_map(move |(name, entries)| {
                entries
                    .iter()
                    .enumerate()
                    .map(move |(i, e)| (group.as_str(), name.as_str(), i, e))
            })
        })
    }

    /// Every entry whose status is not `verified`, in file order.
    #[must_use]
    pub fn unverified(&self) -> Vec<UnverifiedEntry<'_>> {
        self.iter_entries()
            .filter(|(_, _, _, e)| e.status != ParamStatus::Verified)
            .map(|(group, name, index, e)| UnverifiedEntry {
                group,
                name,
                index,
                status: e.status,
                effective_from: e.effective_from.as_deref(),
            })
            .collect()
    }

    /// All rule violations in the file; empty means valid.
    #[must_use]
    pub fn validate(&self) -> Vec<Violation> {
        let mut out = Vec::new();

        let open_conflicts: Vec<&str> = self
            .conflicts
            .iter()
            .filter(|c| c.status == ConflictStatus::Open)
            .map(|c| c.parameter.as_str())
            .collect();

        for (group, names) in &self.parameters {
            for (name, entries) in names {
                let param_path = format!("{group}.{name}");
                let mut previous_from: Option<&str> = None;
                for (i, entry) in entries.iter().enumerate() {
                    let path = format!("{param_path}[{i}]");
                    validate_entry(entry, &path, &mut out);
                    if entry.status == ParamStatus::Conflict
                        && !open_conflicts.iter().any(|p| p.contains(&param_path))
                    {
                        out.push(violation(&path, Problem::ConflictStatusWithoutOpenConflict));
                    }
                    // ISO dates compare correctly as strings.
                    if let Some(from) = entry.effective_from.as_deref() {
                        if previous_from.is_some_and(|prev| prev > from) {
                            out.push(violation(&path, Problem::EntriesOutOfOrder));
                        }
                        previous_from = Some(from);
                    }
                }
            }
        }

        let mut ids = BTreeSet::new();
        for conflict in &self.conflicts {
            let path = format!("conflicts.{}", conflict.id);
            if !ids.insert(conflict.id.as_str()) {
                out.push(violation(&path, Problem::DuplicateConflictId));
            }
            if conflict.status == ConflictStatus::Resolved {
                match conflict.resolved_at.as_deref() {
                    None => out.push(violation(&path, Problem::ResolvedConflictWithoutDate)),
                    Some(d) if !is_iso_date(d) => {
                        out.push(violation(&path, Problem::BadDate(d.to_owned())));
                    }
                    Some(_) => {}
                }
            }
        }
        out
    }
}

impl ParamEntry {
    /// The value as integer agorot, if it is a non-negative shekel string.
    ///
    /// # Errors
    ///
    /// [`Problem::MoneyNotAString`] if the value is not a string, or
    /// [`Problem::BadMoney`] if the string is not an exact shekel amount.
    pub fn value_agorot(&self) -> Result<Agorot, Problem> {
        match &self.value {
            Value::String(s) => {
                parse_shekels(s, Sign::NonNegative).map_err(|e| Problem::BadMoney(s.clone(), e))
            }
            _ => Err(Problem::MoneyNotAString),
        }
    }
}

fn violation(path: &str, problem: Problem) -> Violation {
    Violation {
        path: path.to_owned(),
        problem,
    }
}

fn validate_entry(entry: &ParamEntry, path: &str, out: &mut Vec<Violation>) {
    let has_url = entry.source_url.as_deref().is_some_and(|u| !u.is_empty());
    match entry.status {
        ParamStatus::Verified => {
            if !has_url {
                out.push(violation(path, Problem::VerifiedWithoutSourceUrl));
            }
            if entry.source_type != Some(SourceType::Primary) {
                out.push(violation(path, Problem::VerifiedWithoutPrimarySource));
            }
            if entry.verified_at.is_none() {
                out.push(violation(path, Problem::VerifiedWithoutVerifiedAt));
            }
            if entry.effective_from.is_none() {
                out.push(violation(path, Problem::VerifiedWithoutEffectiveFrom));
            }
        }
        ParamStatus::SecondaryOnly => {
            if !has_url {
                out.push(violation(path, Problem::SecondaryOnlyWithoutSourceUrl));
            }
        }
        ParamStatus::ToVerify | ParamStatus::Conflict => {}
    }

    for date in [
        entry.effective_from.as_deref(),
        entry.effective_to.as_deref(),
        entry.verified_at.as_deref(),
    ]
    .into_iter()
    .flatten()
    {
        if !is_iso_date(date) {
            out.push(violation(path, Problem::BadDate(date.to_owned())));
        }
    }

    let value_path = format!("{path}.value");
    if entry.unit.starts_with("ILS_") {
        // Money: a shekel string; or a structure whose money keys end in `_ils`.
        match &entry.value {
            Value::String(s) => check_money(s, &value_path, out),
            Value::Number(_) => out.push(violation(&value_path, Problem::MoneyNotAString)),
            _ => {}
        }
    }
    check_value_tree(&entry.value, &value_path, out);
}

fn check_money(text: &str, path: &str, out: &mut Vec<Violation>) {
    if let Err(e) = parse_shekels(text, Sign::NonNegative) {
        out.push(violation(path, Problem::BadMoney(text.to_owned(), e)));
    }
}

/// Walks a value: no float numbers anywhere; every `*_ils` key holds a
/// shekel string (or null, for an open-ended bracket).
fn check_value_tree(value: &Value, path: &str, out: &mut Vec<Violation>) {
    match value {
        Value::Number(n) if n.is_f64() => out.push(violation(path, Problem::FloatNumber)),
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                check_value_tree(item, &format!("{path}[{i}]"), out);
            }
        }
        Value::Object(map) => {
            for (key, item) in map {
                let item_path = format!("{path}.{key}");
                if key.ends_with("_ils") {
                    match item {
                        Value::String(s) => check_money(s, &item_path, out),
                        Value::Null => {}
                        _ => out.push(violation(&item_path, Problem::MoneyNotAString)),
                    }
                }
                check_value_tree(item, &item_path, out);
            }
        }
        _ => {}
    }
}

/// `YYYY-MM-DD` with month 01-12 and day 01-31 (calendar validity per
/// month is not checked here).
fn is_iso_date(text: &str) -> bool {
    let b = text.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let digits = |r: std::ops::Range<usize>| b[r].iter().all(u8::is_ascii_digit);
    if !(digits(0..4) && digits(5..7) && digits(8..10)) {
        return false;
    }
    let two = |i: usize| (b[i] - b'0') * 10 + (b[i + 1] - b'0');
    (1..=12).contains(&two(5)) && (1..=31).contains(&two(8))
}

/// Makes an `Option` field's key mandatory while allowing `null`.
fn required_nullable<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    Option::<String>::deserialize(deserializer)
}

#[cfg(test)]
mod tests {
    use super::is_iso_date;

    #[test]
    fn iso_dates() {
        assert!(is_iso_date("2026-12-16"));
        assert!(is_iso_date("1951-01-01"));
        for bad in [
            "2026-13-01",
            "2026-00-10",
            "2026-01-32",
            "2026-1-01",
            "26-01-01",
            "2026/01/01",
            "",
        ] {
            assert!(!is_iso_date(bad), "{bad}");
        }
    }
}
