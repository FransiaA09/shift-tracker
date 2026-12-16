//! User-account operations shared by the HTTP handlers and the console CLI.

use sqlx::SqlitePool;

use super::password::{self, HashError};
use super::phrase::Phrase;
use crate::audit;

/// The single user row.
#[derive(Clone)]
pub struct User {
    pub id: i64,
    pub username: String,
    pub password_hash: String,
    pub recovery_phrase_hash: Option<String>,
}

/// Why an account operation failed. Never carries a submitted value.
#[derive(Debug)]
pub enum AccountError {
    InvalidUsername,
    Policy(&'static str),
    UserExists,
    NoUser,
    Hash,
    Db(sqlx::Error),
}

impl std::fmt::Display for AccountError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidUsername => {
                f.write_str("username must be 1-64 characters, no spaces at the ends")
            }
            Self::Policy(code) => write!(f, "password refused: {code}"),
            Self::UserExists => f.write_str("a user already exists; use `user reset-password`"),
            Self::NoUser => f.write_str("no user exists; use `user create`"),
            Self::Hash => f.write_str("hashing failed"),
            Self::Db(e) => write!(f, "database error: {e}"),
        }
    }
}

impl std::error::Error for AccountError {}

impl From<sqlx::Error> for AccountError {
    fn from(e: sqlx::Error) -> Self {
        Self::Db(e)
    }
}

impl From<HashError> for AccountError {
    fn from(_: HashError) -> Self {
        Self::Hash
    }
}

type Row = (i64, String, String, Option<String>);

fn to_user((id, username, password_hash, recovery_phrase_hash): Row) -> User {
    User {
        id,
        username,
        password_hash,
        recovery_phrase_hash,
    }
}

/// The user with exactly this username.
///
/// # Errors
/// Database errors.
pub async fn find_by_username(
    pool: &SqlitePool,
    username: &str,
) -> Result<Option<User>, sqlx::Error> {
    let row: Option<Row> = sqlx::query_as(
        "SELECT id, username, password_hash, recovery_phrase_hash FROM user WHERE username = ?1",
    )
    .bind(username)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(to_user))
}

/// The user with this id.
///
/// # Errors
/// Database errors.
pub async fn find_by_id(pool: &SqlitePool, id: i64) -> Result<Option<User>, sqlx::Error> {
    let row: Option<Row> = sqlx::query_as(
        "SELECT id, username, password_hash, recovery_phrase_hash FROM user WHERE id = ?1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(to_user))
}

/// Valid username: 1–64 characters, no leading/trailing space, no control character.
#[must_use]
pub fn valid_username(username: &str) -> bool {
    let n = username.chars().count();
    (1..=64).contains(&n) && username == username.trim() && !username.chars().any(char::is_control)
}

/// Creates the single user; returns the recovery phrase (to show once).
///
/// # Errors
/// [`AccountError`].
pub async fn create_user(
    pool: &SqlitePool,
    now: i64,
    username: &str,
    new_password: String,
) -> Result<Phrase, AccountError> {
    if !valid_username(username) {
        return Err(AccountError::InvalidUsername);
    }
    password::check_new_password(&new_password).map_err(AccountError::Policy)?;
    let exists: i64 = sqlx::query_scalar("SELECT count(*) FROM user")
        .fetch_one(pool)
        .await?;
    if exists > 0 {
        return Err(AccountError::UserExists);
    }
    let phrase = Phrase::generate().map_err(|_| AccountError::Hash)?;
    let password_hash = password::hash_blocking(new_password).await?;
    let phrase_hash = password::hash_blocking(phrase.canonical().to_owned()).await?;
    let mut tx = pool.begin().await?;
    sqlx::query(
        "INSERT INTO user (id, username, password_hash, recovery_phrase_hash, password_changed_at, created_at, updated_at) \
         VALUES (1, ?1, ?2, ?3, ?4, ?4, ?4)",
    )
    .bind(username)
    .bind(password_hash)
    .bind(phrase_hash)
    .bind(now)
    .execute(&mut *tx)
    .await
    .map_err(|e| match &e {
        sqlx::Error::Database(d) if d.is_unique_violation() => AccountError::UserExists,
        _ => AccountError::Db(e),
    })?;
    audit::record(
        &mut *tx,
        audit::Entry {
            at: now,
            entity: "user",
            entity_id: Some("1".to_owned()),
            action: "create",
            before: None,
            after: Some(serde_json::json!({ "via": "console" })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(phrase)
}

/// Console emergency reset: new password, every session signed out, new recovery phrase.
///
/// # Errors
/// [`AccountError`].
pub async fn console_reset(
    pool: &SqlitePool,
    now: i64,
    new_password: String,
) -> Result<Phrase, AccountError> {
    password::check_new_password(&new_password).map_err(AccountError::Policy)?;
    let user = find_by_id(pool, 1).await?.ok_or(AccountError::NoUser)?;
    let phrase = Phrase::generate().map_err(|_| AccountError::Hash)?;
    let password_hash = password::hash_blocking(new_password).await?;
    let phrase_hash = password::hash_blocking(phrase.canonical().to_owned()).await?;
    let mut tx = pool.begin().await?;
    set_credentials(&mut tx, user.id, &password_hash, &phrase_hash, now).await?;
    let signed_out = super::session::delete_all(&mut *tx, user.id, None).await?;
    audit::record(
        &mut *tx,
        audit::Entry {
            at: now,
            entity: "user",
            entity_id: Some(user.id.to_string()),
            action: "reset_password",
            before: None,
            after: Some(serde_json::json!({ "via": "console", "sessions_deleted": signed_out })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(phrase)
}

/// Replaces the password hash and the recovery-phrase hash.
///
/// # Errors
/// Database errors.
pub async fn set_credentials(
    tx: &mut sqlx::SqliteConnection,
    user_id: i64,
    password_hash: &str,
    phrase_hash: &str,
    now: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE user SET password_hash = ?1, recovery_phrase_hash = ?2, password_changed_at = ?3, \
         updated_at = max(?3, created_at) WHERE id = ?4",
    )
    .bind(password_hash)
    .bind(phrase_hash)
    .bind(now)
    .bind(user_id)
    .execute(&mut *tx)
    .await?;
    Ok(())
}
