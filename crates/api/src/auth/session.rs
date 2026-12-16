//! Server-side sessions: create, authenticate (idle and absolute expiry), delete.

use sqlx::{Sqlite, SqliteConnection, SqlitePool};

use super::token::SessionToken;

/// Write `last_seen` at most once a minute per session (fewer writes; idle expiry is in days).
const TOUCH_EVERY_SECS: i64 = 60;

/// Session lifetimes (ADR-0003, accepted at G0: idle 14 days, absolute 60 days).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lifetimes {
    pub idle_secs: i64,
    pub absolute_secs: i64,
}

impl Lifetimes {
    pub const ADR_0003: Self = Self {
        idle_secs: 14 * 24 * 60 * 60,
        absolute_secs: 60 * 24 * 60 * 60,
    };
}

/// A valid session row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    pub id: i64,
    pub user_id: i64,
    pub created_at: i64,
    pub last_seen: i64,
    pub expires_at: i64,
    pub idle_expires_at: i64,
}

/// Creates a session for `user_id`; returns the token (to send once) and the row id.
///
/// # Errors
/// Database errors, or the OS random source failing (reported as a protocol error).
pub async fn create(
    conn: &mut SqliteConnection,
    user_id: i64,
    now: i64,
    life: Lifetimes,
) -> Result<(SessionToken, i64), sqlx::Error> {
    let token = SessionToken::generate()
        .map_err(|_| sqlx::Error::Protocol("OS random source failed".into()))?;
    let expires_at = now + life.absolute_secs;
    let idle_expires_at = (now + life.idle_secs).min(expires_at);
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO session (user_id, token_hash, created_at, last_seen, expires_at, idle_expires_at) \
         VALUES (?1, ?2, ?3, ?3, ?4, ?5) RETURNING id",
    )
    .bind(user_id)
    .bind(token.digest().as_slice())
    .bind(now)
    .bind(expires_at)
    .bind(idle_expires_at)
    .fetch_one(&mut *conn)
    .await?;
    Ok((token, id))
}

/// Looks the token up by its SHA-256; returns the session if it has not expired, and moves its
/// idle expiry forward. An expired session is deleted.
///
/// # Errors
/// Database errors.
pub async fn authenticate(
    pool: &SqlitePool,
    token: &SessionToken,
    now: i64,
    life: Lifetimes,
) -> Result<Option<Session>, sqlx::Error> {
    let digest = token.digest();
    let row: Option<(i64, i64, i64, i64, i64, i64)> = sqlx::query_as(
        "SELECT id, user_id, created_at, last_seen, expires_at, idle_expires_at \
         FROM session WHERE token_hash = ?1",
    )
    .bind(digest.as_slice())
    .fetch_optional(pool)
    .await?;
    let Some((id, user_id, created_at, last_seen, expires_at, idle_expires_at)) = row else {
        return Ok(None);
    };
    if now >= expires_at || now >= idle_expires_at {
        sqlx::query("DELETE FROM session WHERE id = ?1")
            .bind(id)
            .execute(pool)
            .await?;
        return Ok(None);
    }
    let mut session = Session {
        id,
        user_id,
        created_at,
        last_seen,
        expires_at,
        idle_expires_at,
    };
    if now - last_seen >= TOUCH_EVERY_SECS {
        session.last_seen = now;
        session.idle_expires_at = (now + life.idle_secs).min(expires_at);
        sqlx::query("UPDATE session SET last_seen = ?1, idle_expires_at = ?2 WHERE id = ?3")
            .bind(session.last_seen)
            .bind(session.idle_expires_at)
            .bind(id)
            .execute(pool)
            .await?;
    }
    Ok(Some(session))
}

/// Deletes sessions of `user_id`, except `keep` if given; returns how many were deleted.
///
/// # Errors
/// Database errors.
pub async fn delete_all<'e, E>(exec: E, user_id: i64, keep: Option<i64>) -> Result<u64, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = Sqlite>,
{
    let done = sqlx::query("DELETE FROM session WHERE user_id = ?1 AND id IS NOT ?2")
        .bind(user_id)
        .bind(keep)
        .execute(exec)
        .await?;
    Ok(done.rows_affected())
}

/// Deletes one session; returns whether it existed.
///
/// # Errors
/// Database errors.
pub async fn delete_one<'e, E>(exec: E, id: i64) -> Result<bool, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = Sqlite>,
{
    let done = sqlx::query("DELETE FROM session WHERE id = ?1")
        .bind(id)
        .execute(exec)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// Deletes every expired session (housekeeping at sign-in).
///
/// # Errors
/// Database errors.
pub async fn delete_expired<'e, E>(exec: E, now: i64) -> Result<u64, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = Sqlite>,
{
    let done = sqlx::query("DELETE FROM session WHERE expires_at <= ?1 OR idle_expires_at <= ?1")
        .bind(now)
        .execute(exec)
        .await?;
    Ok(done.rows_affected())
}
