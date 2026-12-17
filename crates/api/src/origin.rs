//! Origin-secret check (ADR-0002, decision item 2).
//!
//! The front (Vercel in production, Caddy in local staging) sets `x-origin-secret` on every
//! `/api` request it forwards. When a secret is configured (`SHIFT_API_ORIGIN_SECRET`, and
//! optionally `SHIFT_API_ORIGIN_SECRET_PREVIOUS` during rotation), every request without a
//! matching header is answered `404` with an empty body, before any route or session logic, so a
//! direct call to the tunnel address learns nothing. With no secret configured (local
//! development, tests) there is no check.
//!
//! Only SHA-256 digests of the secrets are kept in memory; the comparison is over digests of
//! fixed length with no early exit, so its time does not depend on where the values differ.
//!
//! The login limiter (`auth::limit`) is one process-wide counter and reads no client address, so
//! it never trusts `x-forwarded-for` / `x-real-ip` (ADR-0002 item 6 holds trivially).

use std::fmt;
use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use sha2::{Digest, Sha256};

/// Request header set by the front.
pub const HEADER: &str = "x-origin-secret";
/// Shortest accepted secret, in bytes (the runbook generates 64 hex characters).
pub const MIN_SECRET_BYTES: usize = 32;

/// The accepted secrets, as SHA-256 digests. Empty = no check.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct OriginSecrets(Arc<[[u8; 32]]>);

impl fmt::Debug for OriginSecrets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "OriginSecrets({} configured)", self.0.len())
    }
}

fn digest(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

/// Constant-time equality of two digests.
fn same(a: &[u8; 32], b: &[u8; 32]) -> bool {
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

impl OriginSecrets {
    /// No secret: every request passes (local development).
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }

    /// The current secret and, during rotation, the previous one.
    #[must_use]
    pub fn new<S: AsRef<[u8]>>(secrets: &[S]) -> Self {
        Self(secrets.iter().map(|s| digest(s.as_ref())).collect())
    }

    #[must_use]
    pub fn is_enabled(&self) -> bool {
        !self.0.is_empty()
    }

    /// Whether `presented` matches one of the secrets. Every secret is compared, so the time
    /// does not reveal which one matched.
    #[must_use]
    pub fn accepts(&self, presented: Option<&[u8]>) -> bool {
        let Some(presented) = presented else {
            return false;
        };
        let d = digest(presented);
        self.0.iter().fold(false, |ok, s| ok | same(&d, s))
    }
}

/// Middleware: refuses (404, empty body) any request without a valid origin secret when one is
/// configured.
pub async fn require_origin(
    State(secrets): State<OriginSecrets>,
    req: Request,
    next: Next,
) -> Response {
    if secrets.is_enabled() {
        let presented = req
            .headers()
            .get(HEADER)
            .map(axum::http::HeaderValue::as_bytes);
        if !secrets.accepts(presented) {
            return StatusCode::NOT_FOUND.into_response();
        }
    }
    next.run(req).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_current_or_previous_only() {
        let s = OriginSecrets::new(&["a".repeat(64), "b".repeat(64)]);
        assert!(s.is_enabled());
        assert!(s.accepts(Some("a".repeat(64).as_bytes())));
        assert!(s.accepts(Some("b".repeat(64).as_bytes())));
        assert!(!s.accepts(Some("c".repeat(64).as_bytes())));
        assert!(!s.accepts(Some(b"")));
        assert!(!s.accepts(None));
        assert!(!OriginSecrets::none().is_enabled());
    }

    #[test]
    fn debug_never_shows_a_secret() {
        let s = OriginSecrets::new(&["secret-value-secret-value-secret-value"]);
        assert_eq!(format!("{s:?}"), "OriginSecrets(1 configured)");
    }
}
