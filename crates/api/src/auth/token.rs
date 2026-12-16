//! Session tokens and the session cookie (ADR-0003).
//!
//! A token is 256 bits from the OS CSPRNG, sent to the browser once as 64 hex characters in the
//! `__Host-session` cookie. Only `SHA-256(token)` is stored.

use axum::http::header::COOKIE;
use axum::http::{HeaderMap, HeaderValue};
use sha2::{Digest, Sha256};

/// Cookie name. The `__Host-` prefix makes the browser require `Secure`, `Path=/` and no `Domain`.
pub const COOKIE_NAME: &str = "__Host-session";
const TOKEN_BYTES: usize = 32;
const HEX: &[u8; 16] = b"0123456789abcdef";

/// A session token. `Debug` never shows it.
pub struct SessionToken([u8; TOKEN_BYTES]);

impl SessionToken {
    /// # Errors
    /// The OS random source failed.
    pub fn generate() -> Result<Self, getrandom::Error> {
        let mut bytes = [0u8; TOKEN_BYTES];
        getrandom::fill(&mut bytes)?;
        Ok(Self(bytes))
    }

    /// Parses the cookie value (exactly 64 lower-case hex characters).
    #[must_use]
    pub fn from_hex(value: &str) -> Option<Self> {
        let raw = value.as_bytes();
        if raw.len() != TOKEN_BYTES * 2 {
            return None;
        }
        let mut bytes = [0u8; TOKEN_BYTES];
        for (out, pair) in bytes.iter_mut().zip(raw.as_chunks::<2>().0) {
            *out = (nibble(pair[0])? << 4) | nibble(pair[1])?;
        }
        Some(Self(bytes))
    }

    #[must_use]
    pub fn to_hex(&self) -> String {
        let mut s = String::with_capacity(TOKEN_BYTES * 2);
        for b in self.0 {
            s.push(char::from(HEX[usize::from(b >> 4)]));
            s.push(char::from(HEX[usize::from(b & 0x0f)]));
        }
        s
    }

    /// `SHA-256(token)`, the only form that is stored.
    #[must_use]
    pub fn digest(&self) -> [u8; 32] {
        Sha256::digest(self.0).into()
    }

    /// `Set-Cookie` value that stores this token for `max_age_secs`.
    #[must_use]
    pub fn set_cookie(&self, max_age_secs: i64) -> HeaderValue {
        let value = format!(
            "{COOKIE_NAME}={}; Path=/; Max-Age={max_age_secs}; HttpOnly; Secure; SameSite=Strict",
            self.to_hex()
        );
        HeaderValue::from_str(&value).unwrap_or_else(|_| clear_cookie())
    }
}

impl Drop for SessionToken {
    fn drop(&mut self) {
        self.0.fill(0);
    }
}

impl std::fmt::Debug for SessionToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SessionToken(<redacted>)")
    }
}

/// `Set-Cookie` value that removes the session cookie.
#[must_use]
pub fn clear_cookie() -> HeaderValue {
    HeaderValue::from_static(
        "__Host-session=; Path=/; Max-Age=0; HttpOnly; Secure; SameSite=Strict",
    )
}

/// The session token from the request's `Cookie` headers, if one is well formed.
#[must_use]
pub fn from_headers(headers: &HeaderMap) -> Option<SessionToken> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, _)| *name == COOKIE_NAME)
        .and_then(|(_, value)| SessionToken::from_hex(value.trim()))
}

/// True when the request carries a session cookie at all (valid or not).
#[must_use]
pub fn has_cookie(headers: &HeaderMap) -> bool {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .any(|v| v.contains(COOKIE_NAME))
}

fn nibble(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_random_round_trip_and_never_debug_print() {
        let a = SessionToken::generate().unwrap();
        let b = SessionToken::generate().unwrap();
        assert_ne!(a.to_hex(), b.to_hex());
        assert_eq!(a.to_hex().len(), 64);
        let parsed = SessionToken::from_hex(&a.to_hex()).unwrap();
        assert_eq!(parsed.digest(), a.digest());
        assert!(!format!("{a:?}").contains(&a.to_hex()));
        assert!(SessionToken::from_hex("zz").is_none());
        assert!(SessionToken::from_hex(&"G".repeat(64)).is_none());
    }

    #[test]
    fn cookie_attributes() {
        let t = SessionToken::generate().unwrap();
        let c = t.set_cookie(100);
        let c = c.to_str().unwrap();
        assert!(c.starts_with("__Host-session="));
        for attr in [
            "Path=/",
            "Max-Age=100",
            "HttpOnly",
            "Secure",
            "SameSite=Strict",
        ] {
            assert!(c.contains(attr), "{c}");
        }
        assert!(!c.contains("Domain"));
    }

    #[test]
    fn cookie_is_found_among_others() {
        let t = SessionToken::generate().unwrap();
        let mut h = HeaderMap::new();
        h.insert(
            COOKIE,
            HeaderValue::from_str(&format!("a=b; {COOKIE_NAME}={}; c=d", t.to_hex())).unwrap(),
        );
        assert_eq!(from_headers(&h).unwrap().digest(), t.digest());
    }
}
