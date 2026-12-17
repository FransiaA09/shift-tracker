//! Configuration from environment variables.
//!
//! | Variable                  | Required | Default          | Meaning                                  |
//! | ------------------------- | -------- | ---------------- | ---------------------------------------- |
//! | `SHIFT_API_BIND`          | no       | `127.0.0.1:8080` | Socket address to listen on              |
//! | `SHIFT_API_DATABASE_PATH` | yes      | —                | Path of the SQLite file (created if new) |
//! | `SHIFT_API_LOG_LEVEL`     | no       | `info`           | `error`, `warn`, `info`, `debug`, `trace` |
//! | `SHIFT_API_ORIGIN_SECRET` | no       | none (no check)  | Required `x-origin-secret` value, ≥ 32 bytes (ADR-0002) |
//! | `SHIFT_API_ORIGIN_SECRET_PREVIOUS` | no | none        | Also accepted during rotation; needs the one above |
//! Error messages name the variable but never echo its value, so a future secret variable
//! cannot leak into the logs through a parse error.

use std::fmt;
use std::net::SocketAddr;
use std::path::PathBuf;

use tracing::Level;

use crate::origin::{MIN_SECRET_BYTES, OriginSecrets};

pub const ENV_BIND: &str = "SHIFT_API_BIND";
pub const ENV_DATABASE_PATH: &str = "SHIFT_API_DATABASE_PATH";
pub const ENV_LOG_LEVEL: &str = "SHIFT_API_LOG_LEVEL";
pub const ENV_ORIGIN_SECRET: &str = "SHIFT_API_ORIGIN_SECRET";
pub const ENV_ORIGIN_SECRET_PREVIOUS: &str = "SHIFT_API_ORIGIN_SECRET_PREVIOUS";

const DEFAULT_BIND: &str = "127.0.0.1:8080";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub bind: SocketAddr,
    pub database_path: PathBuf,
    pub log_level: Level,
    /// Digests only; `Debug` never shows a secret.
    pub origin_secrets: OriginSecrets,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ConfigError {
    Missing(&'static str),
    Invalid(&'static str),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(name) => write!(f, "environment variable {name} is required"),
            Self::Invalid(name) => write!(f, "environment variable {name} has an invalid value"),
        }
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    /// Reads the configuration from the process environment.
    ///
    /// # Errors
    /// Returns [`ConfigError`] when a required variable is missing, a value does not parse,
    /// or a value is not valid Unicode.
    pub fn from_env() -> Result<Self, ConfigError> {
        let mut invalid_unicode = None;
        let config = Self::from_lookup(|name| match std::env::var(name) {
            Ok(value) => Some(value),
            Err(std::env::VarError::NotPresent) => None,
            Err(std::env::VarError::NotUnicode(_)) => {
                invalid_unicode = Some(name);
                None
            }
        });
        if let Some(name) = invalid_unicode {
            return Err(ConfigError::Invalid(name));
        }
        config
    }

    /// Builds the configuration from any key lookup (used by tests; no process-global state).
    ///
    /// # Errors
    /// Returns [`ConfigError`] when a required key is missing or a value does not parse.
    pub fn from_lookup(
        mut lookup: impl FnMut(&'static str) -> Option<String>,
    ) -> Result<Self, ConfigError> {
        let bind = lookup(ENV_BIND)
            .unwrap_or_else(|| DEFAULT_BIND.to_owned())
            .trim()
            .parse::<SocketAddr>()
            .map_err(|_| ConfigError::Invalid(ENV_BIND))?;

        let database_path = lookup(ENV_DATABASE_PATH)
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
            .ok_or(ConfigError::Missing(ENV_DATABASE_PATH))?;

        let log_level = match lookup(ENV_LOG_LEVEL) {
            None => Level::INFO,
            Some(v) => parse_level(&v).ok_or(ConfigError::Invalid(ENV_LOG_LEVEL))?,
        };

        let mut secret = |name: &'static str| -> Result<Option<String>, ConfigError> {
            match lookup(name).map(|v| v.trim().to_owned()) {
                None => Ok(None),
                Some(v) if v.is_empty() => Ok(None),
                Some(v) if v.len() < MIN_SECRET_BYTES => Err(ConfigError::Invalid(name)),
                Some(v) => Ok(Some(v)),
            }
        };
        let current = secret(ENV_ORIGIN_SECRET)?;
        let previous = secret(ENV_ORIGIN_SECRET_PREVIOUS)?;
        let origin_secrets = match (current, previous) {
            (None, None) => OriginSecrets::none(),
            (None, Some(_)) => return Err(ConfigError::Missing(ENV_ORIGIN_SECRET)),
            (Some(c), None) => OriginSecrets::new(&[c]),
            (Some(c), Some(p)) => OriginSecrets::new(&[c, p]),
        };

        Ok(Self {
            bind,
            database_path: PathBuf::from(database_path),
            log_level,
            origin_secrets,
        })
    }
}

fn parse_level(value: &str) -> Option<Level> {
    match value.trim().to_ascii_lowercase().as_str() {
        "error" => Some(Level::ERROR),
        "warn" => Some(Level::WARN),
        "info" => Some(Level::INFO),
        "debug" => Some(Level::DEBUG),
        "trace" => Some(Level::TRACE),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn from(pairs: &[(&str, &str)]) -> Result<Config, ConfigError> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        Config::from_lookup(|k| map.get(k).cloned())
    }

    #[test]
    fn defaults_apply_when_only_the_database_is_given() {
        let c = from(&[(ENV_DATABASE_PATH, "/data/shift.db")]).unwrap();
        assert_eq!(c.bind, "127.0.0.1:8080".parse().unwrap());
        assert_eq!(c.database_path, PathBuf::from("/data/shift.db"));
        assert_eq!(c.log_level, Level::INFO);
        assert!(!c.origin_secrets.is_enabled());
    }

    #[test]
    fn origin_secrets_are_read_checked_and_never_echoed() {
        let good = "f".repeat(64);
        let old = "e".repeat(64);
        let c = from(&[(ENV_DATABASE_PATH, "x.db"), (ENV_ORIGIN_SECRET, &good)]).unwrap();
        assert!(c.origin_secrets.accepts(Some(good.as_bytes())));
        assert!(!c.origin_secrets.accepts(Some(old.as_bytes())));
        assert!(!format!("{c:?}").contains(&good));

        let c = from(&[
            (ENV_DATABASE_PATH, "x.db"),
            (ENV_ORIGIN_SECRET, &good),
            (ENV_ORIGIN_SECRET_PREVIOUS, &old),
        ])
        .unwrap();
        assert!(c.origin_secrets.accepts(Some(old.as_bytes())));

        let short = from(&[(ENV_DATABASE_PATH, "x.db"), (ENV_ORIGIN_SECRET, "short")]);
        assert_eq!(short, Err(ConfigError::Invalid(ENV_ORIGIN_SECRET)));
        let only_previous = from(&[
            (ENV_DATABASE_PATH, "x.db"),
            (ENV_ORIGIN_SECRET_PREVIOUS, &old),
        ]);
        assert_eq!(only_previous, Err(ConfigError::Missing(ENV_ORIGIN_SECRET)));
        let blank = from(&[(ENV_DATABASE_PATH, "x.db"), (ENV_ORIGIN_SECRET, "  ")]).unwrap();
        assert!(!blank.origin_secrets.is_enabled());
    }

    #[test]
    fn database_path_is_required() {
        assert_eq!(from(&[]), Err(ConfigError::Missing(ENV_DATABASE_PATH)));
        assert_eq!(
            from(&[(ENV_DATABASE_PATH, "   ")]),
            Err(ConfigError::Missing(ENV_DATABASE_PATH))
        );
    }

    #[test]
    fn invalid_values_are_rejected_without_echoing_them() {
        let err = from(&[(ENV_DATABASE_PATH, "x.db"), (ENV_BIND, "not-an-address")]).unwrap_err();
        assert_eq!(err, ConfigError::Invalid(ENV_BIND));
        assert!(!err.to_string().contains("not-an-address"));

        let err = from(&[(ENV_DATABASE_PATH, "x.db"), (ENV_LOG_LEVEL, "loud")]).unwrap_err();
        assert_eq!(err, ConfigError::Invalid(ENV_LOG_LEVEL));
    }

    #[test]
    fn explicit_values_are_used() {
        let c = from(&[
            (ENV_DATABASE_PATH, "x.db"),
            (ENV_BIND, "0.0.0.0:9000"),
            (ENV_LOG_LEVEL, "DEBUG"),
        ])
        .unwrap();
        assert_eq!(c.bind, "0.0.0.0:9000".parse().unwrap());
        assert_eq!(c.log_level, Level::DEBUG);
    }
}
