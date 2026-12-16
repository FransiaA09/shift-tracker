//! The source of "now". Injected through [`crate::AppState`] so tests can move time forward
//! without sleeping (session expiry, growing delay).

use std::fmt::Debug;
use std::time::{SystemTime, UNIX_EPOCH};

/// Returns the current instant as unix seconds in UTC (invariant: UTC instants).
pub trait Clock: Send + Sync + Debug {
    fn now(&self) -> i64;
}

/// The operating-system clock.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
    }
}
