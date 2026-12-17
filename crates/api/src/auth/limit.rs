//! In-memory limit on failed sign-in and recovery attempts (light scope, D14).
//!
//! One counter for the whole process (there is one user, and behind the proxy every request
//! comes from the same address anyway). Only failures against the real username count, so the
//! lock cannot be triggered by someone who does not know it. The first few failures are free; after that each failure
//! locks both endpoints for a growing time, capped. A success resets the counter. A restart
//! resets it too, which is acceptable for a private app.

use std::sync::Mutex;

/// Failures allowed before the first lock.
const FREE_FAILURES: u32 = 5;
/// Lock after the first counted failure; doubles with each further failure.
const BASE_LOCK_SECS: i64 = 30;
/// Longest lock.
const MAX_LOCK_SECS: i64 = 15 * 60;

#[derive(Debug, Default)]
struct State {
    failures: u32,
    locked_until: i64,
}

/// Shared limiter (held in [`crate::AppState`]).
#[derive(Debug, Default)]
pub struct Limiter {
    state: Mutex<State>,
}

impl Limiter {
    /// `Err(seconds_left)` while locked.
    ///
    /// # Errors
    /// The number of seconds until the next attempt is allowed.
    pub fn check(&self, now: i64) -> Result<(), i64> {
        let s = self.lock();
        if now < s.locked_until {
            Err(s.locked_until - now)
        } else {
            Ok(())
        }
    }

    /// Records a failed attempt.
    pub fn failure(&self, now: i64) {
        let mut s = self.lock();
        s.failures = s.failures.saturating_add(1);
        if s.failures > FREE_FAILURES {
            let extra = (s.failures - FREE_FAILURES - 1).min(16);
            let secs = BASE_LOCK_SECS.saturating_mul(1 << extra).min(MAX_LOCK_SECS);
            s.locked_until = now.saturating_add(secs);
        }
    }

    /// Records a success: the counter starts over.
    pub fn success(&self) {
        *self.lock() = State::default();
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        // A poisoned lock only means another thread panicked mid-update; the data is two integers.
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_failures_then_growing_capped_lock() {
        let l = Limiter::default();
        for _ in 0..FREE_FAILURES {
            l.failure(1000);
            assert_eq!(l.check(1000), Ok(()));
        }
        l.failure(1000);
        assert_eq!(l.check(1000), Err(BASE_LOCK_SECS));
        assert_eq!(l.check(1000 + BASE_LOCK_SECS), Ok(()));
        l.failure(2000);
        assert_eq!(l.check(2000), Err(2 * BASE_LOCK_SECS));
        for _ in 0..40 {
            l.failure(3000);
        }
        assert_eq!(l.check(3000), Err(MAX_LOCK_SECS));
        l.success();
        assert_eq!(l.check(3000), Ok(()));
    }
}
