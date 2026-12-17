//! HTTP API of the single-user shift tracker.
//!
//! The binary (`src/main.rs`) wires these modules together: configuration from the environment,
//! the SQLite pool with embedded migrations, the axum router and graceful shutdown.
//! The API never computes pay or tax itself; that is `crates/rules` (ADR-0004).

#![deny(clippy::float_arithmetic)]

use std::sync::Arc;

pub mod audit;
pub mod auth;
pub mod bonuses;
pub mod clock;
pub mod config;
pub mod day_marks;
pub mod db;
pub mod estimate;
pub mod export;
pub mod holidays;
pub mod minimum_wage;
pub mod origin;
pub mod pdf;
pub mod routes;
pub mod server;
pub mod shifts;
pub mod tax_profile;
pub mod telemetry;
pub mod time;
pub mod totals;
pub mod travel;
pub mod workplaces;

use auth::limit::Limiter;
use auth::password::{self, HashError};
use auth::session::Lifetimes;
use clock::{Clock, SystemClock};

/// Shared state handed to every handler.
#[derive(Clone, Debug)]
pub struct AppState {
    pub pool: sqlx::SqlitePool,
    pub clock: Arc<dyn Clock>,
    pub lifetimes: Lifetimes,
    /// Argon2id hash of a random value, verified against when the username is unknown so the
    /// response time does not reveal whether it exists.
    pub dummy_hash: Arc<str>,
    /// Serialises the Argon2id work of login, recover and change-password.
    pub auth_gate: Arc<tokio::sync::Mutex<()>>,
    pub limiter: Arc<Limiter>,
    /// `x-origin-secret` values accepted (ADR-0002); empty = no check.
    pub origin_secrets: origin::OriginSecrets,
}

impl AppState {
    /// State with the system clock and the ADR-0003 session lifetimes.
    ///
    /// # Errors
    /// [`HashError`] when the dummy hash cannot be made (OS random source).
    pub fn new(pool: sqlx::SqlitePool) -> Result<Self, HashError> {
        Self::with_clock(pool, Arc::new(SystemClock))
    }

    /// State with an injected clock (tests).
    ///
    /// # Errors
    /// [`HashError`] when the dummy hash cannot be made.
    pub fn with_clock(pool: sqlx::SqlitePool, clock: Arc<dyn Clock>) -> Result<Self, HashError> {
        let dummy = auth::token::SessionToken::generate()
            .map_err(|_| HashError)?
            .to_hex();
        Ok(Self {
            pool,
            clock,
            lifetimes: Lifetimes::ADR_0003,
            dummy_hash: password::hash(&dummy)?.into(),
            auth_gate: Arc::new(tokio::sync::Mutex::new(())),
            limiter: Arc::new(Limiter::default()),
            origin_secrets: origin::OriginSecrets::none(),
        })
    }

    /// The same state, requiring one of `secrets` in `x-origin-secret`.
    #[must_use]
    pub fn with_origin_secrets(mut self, secrets: origin::OriginSecrets) -> Self {
        self.origin_secrets = secrets;
        self
    }
}
