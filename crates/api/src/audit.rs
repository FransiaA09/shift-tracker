//! Append-only audit log of every mutation (`audit_log`, migration 0005).
//!
//! Callers pass only identifiers, counts and outcomes: never a password, recovery phrase, token,
//! cookie or a submitted username (a password typed into the username field must not be kept).

use serde_json::Value;
use sqlx::Sqlite;

/// One audit entry.
#[derive(Debug)]
pub struct Entry<'a> {
    pub at: i64,
    pub entity: &'a str,
    pub entity_id: Option<String>,
    pub action: &'a str,
    pub before: Option<Value>,
    pub after: Option<Value>,
}

/// Appends `entry`.
///
/// # Errors
/// Database errors.
pub async fn record<'e, E>(exec: E, entry: Entry<'_>) -> Result<(), sqlx::Error>
where
    E: sqlx::Executor<'e, Database = Sqlite>,
{
    sqlx::query(
        "INSERT INTO audit_log (at_utc, entity, entity_id, action, before_json, after_json) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )
    .bind(entry.at)
    .bind(entry.entity)
    .bind(entry.entity_id)
    .bind(entry.action)
    .bind(entry.before.map(|v| v.to_string()))
    .bind(entry.after.map(|v| v.to_string()))
    .execute(exec)
    .await?;
    Ok(())
}
