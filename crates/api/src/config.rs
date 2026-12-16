//! Configuration from environment variables.
//!
//! | Variable                  | Required | Default          | Meaning                                  |
//! | ------------------------- | -------- | ---------------- | ---------------------------------------- |
//! | `SHIFT_API_BIND`          | no       | `127.0.0.1:8080` | Socket address to listen on              |
//! | `SHIFT_API_DATABASE_PATH` | yes      | —                | Path of the SQLite file (created if new) |
//! | `SHIFT_API_LOG_LEVEL`     | no       | `info`           | `error`, `warn`, `info`, `debug`, `trace` |
//! Error messages name the variable but never echo its value, so a future secret variable
//! cannot leak into the logs through a parse error.

use std::fmt;
use std::net::SocketAddr;
use std::path::PathBuf;

use tracing::Level;

pub const ENV_BIND: &str = "SHIFT_API_BIND";
pub const ENV_DATABASE_PATH: &str = "SHIFT_API_DATABASE_PATH";
pub const ENV_LOG_LEVEL: &str = "SHIFT_API_LOG_LEVEL";

const DEFAULT_BIND: &str = "127.0.0.1:8080";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub bind: SocketAddr,
    pub database_path: PathBuf,
    pub log_level: Level,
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

        Ok(Self {
            bind,
            database_path: PathBuf::from(database_path),
            log_level,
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
