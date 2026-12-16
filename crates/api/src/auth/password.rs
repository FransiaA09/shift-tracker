//! Argon2id hashing of the password and the recovery phrase (PHC strings, unique random salt,
//! argon2 crate default parameters: m = 19 MiB, t = 2, p = 1).

use argon2::Argon2;
use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};

/// Longest password accepted, in bytes (bounds hashing cost).
pub const MAX_PASSWORD_BYTES: usize = 256;
/// Shortest new password, in characters.
pub const MIN_PASSWORD_CHARS: usize = 8;

/// Hashing failed (OS random source). Carries no input.
#[derive(Debug, PartialEq, Eq)]
pub struct HashError;

impl std::fmt::Display for HashError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("argon2id hashing failed")
    }
}

impl std::error::Error for HashError {}

/// Checks a new password; returns an error code.
///
/// # Errors
/// `password_too_short` or `password_too_long`.
pub fn check_new_password(password: &str) -> Result<(), &'static str> {
    if password.len() > MAX_PASSWORD_BYTES {
        return Err("password_too_long");
    }
    if password.chars().count() < MIN_PASSWORD_CHARS {
        return Err("password_too_short");
    }
    Ok(())
}

/// Hashes `secret` with a fresh random salt; returns the PHC string.
///
/// # Errors
/// [`HashError`] when the OS random source fails.
pub fn hash(secret: &str) -> Result<String, HashError> {
    Argon2::default()
        .hash_password(secret.as_bytes())
        .map(|h| h.to_string())
        .map_err(|_| HashError)
}

/// True when `secret` matches the PHC string. A malformed PHC string never matches.
#[must_use]
pub fn verify(phc: &str, secret: &str) -> bool {
    PasswordHash::new(phc).is_ok_and(|parsed| {
        Argon2::default()
            .verify_password(secret.as_bytes(), &parsed)
            .is_ok()
    })
}

/// Hashes on the blocking pool.
///
/// # Errors
/// [`HashError`] when hashing fails.
pub async fn hash_blocking(secret: String) -> Result<String, HashError> {
    tokio::task::spawn_blocking(move || hash(&secret))
        .await
        .map_err(|_| HashError)?
}

/// Verifies on the blocking pool.
pub async fn verify_blocking(phc: String, secret: String) -> bool {
    tokio::task::spawn_blocking(move || verify(&phc, &secret))
        .await
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_is_argon2id_salted_and_verifies() {
        let a = hash("correct horse").unwrap();
        let b = hash("correct horse").unwrap();
        assert!(a.starts_with("$argon2id$"), "{a}");
        assert_ne!(a, b);
        assert!(verify(&a, "correct horse"));
        assert!(!verify(&a, "correct hors"));
        assert!(!verify("junk", "x"));
    }

    #[test]
    fn policy() {
        assert_eq!(check_new_password("short"), Err("password_too_short"));
        assert_eq!(
            check_new_password(&"x".repeat(300)),
            Err("password_too_long")
        );
        assert_eq!(check_new_password("long enough"), Ok(()));
    }
}
