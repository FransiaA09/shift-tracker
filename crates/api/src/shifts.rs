//! `/api/shifts*` (T2.3, T2.4): idempotent upsert with a client-generated UUID, so the
//! offline queue can replay any request safely.
//!
//! Start the clock = `PUT` with `end_utc: null`; stop it = `PUT` of the same id with `end_utc`.
//! At most one open shift exists (partial unique index `shift_one_open`, migration 0003); a
//! second one is refused with `409 open_shift_exists`. Replay rules:
//! - a `PUT` identical to the stored shift changes nothing (no audit row, same `updated_at`);
//! - a `PUT` with `end_utc: null` for a shift that is already closed is a stale replay of the
//!   start: the stored shift is returned unchanged (a closed shift is never reopened);
//! - a `PUT` for a deleted shift returns `410 shift_deleted` (never resurrected).

#![allow(clippy::missing_errors_doc)]

use axum::Json;
use axum::extract::{Path, RawQuery, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use sqlx::{Row, SqliteConnection};

use crate::auth::handlers::{ApiError, ApiJson};
use crate::time::{format_instant, local_midnight, parse_date, parse_instant, query_param};
use crate::{AppState, audit, workplaces};

/// Longest accepted shift (input sanity: a forgotten clock must be corrected by hand).
pub const MAX_SHIFT_SECS: i64 = 48 * 3600;
/// Longest accepted break.
const MAX_BREAK_MINUTES: i64 = 24 * 60;
const MAX_NOTE_CHARS: usize = 2000;
/// Earliest accepted instant: 2000-01-01T00:00:00Z.
const MIN_INSTANT: i64 = 946_684_800;
/// How far ahead of "now" a shift may start.
const MAX_FUTURE_SECS: i64 = 366 * 86_400;
/// Longest date range for a list query, in days.
const MAX_RANGE_DAYS: i64 = 366;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Clock,
    Manual,
}

impl Source {
    fn as_str(self) -> &'static str {
        match self {
            Self::Clock => "clock",
            Self::Manual => "manual",
        }
    }
}

/// A shift as returned by the API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Shift {
    pub id: String,
    pub workplace_id: i64,
    pub start_utc: String,
    pub end_utc: Option<String>,
    pub break_minutes: i64,
    pub source: Source,
    pub note: Option<String>,
    pub updated_at: String,
}

/// Body of `PUT /api/shifts/{id}`: the Shift without `updated_at`. `id` is optional and must
/// equal the path id when present.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShiftInput {
    #[serde(default)]
    pub id: Option<String>,
    pub workplace_id: i64,
    pub start_utc: String,
    #[serde(default)]
    pub end_utc: Option<String>,
    #[serde(default)]
    pub break_minutes: i64,
    pub source: Source,
    #[serde(default)]
    pub note: Option<String>,
}

/// The stored, comparable part of a shift.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Fields {
    workplace_id: i64,
    start: i64,
    end: Option<i64>,
    break_minutes: i64,
    source: Source,
    note: Option<String>,
}

struct Stored {
    fields: Fields,
    updated_at: i64,
    deleted: bool,
}

/// True for a lowercase canonical UUID version 4 (`crypto.randomUUID()`).
#[must_use]
pub fn is_uuid_v4(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 36
        && b.iter().enumerate().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => *c == b'-',
            _ => c.is_ascii_digit() || (b'a'..=b'f').contains(c),
        })
        && b[14] == b'4'
        && matches!(b[19], b'8' | b'9' | b'a' | b'b')
}

fn to_shift(id: &str, f: &Fields, updated_at: i64) -> Shift {
    Shift {
        id: id.to_owned(),
        workplace_id: f.workplace_id,
        start_utc: format_instant(f.start),
        end_utc: f.end.map(format_instant),
        break_minutes: f.break_minutes,
        source: f.source,
        note: f.note.clone(),
        updated_at: format_instant(updated_at),
    }
}

/// The shared column list, as a macro so queries stay `&'static str` (`concat!`).
macro_rules! select_shift {
    () => {
        "SELECT id, workplace_id, start_utc, end_utc, break_minutes, source, note, updated_at, \
         deleted_at IS NOT NULL AS deleted FROM shift"
    };
}

fn row_fields(row: &sqlx::sqlite::SqliteRow) -> Result<(String, Stored), sqlx::Error> {
    let source: String = row.try_get("source")?;
    let source = match source.as_str() {
        "clock" => Source::Clock,
        "manual" => Source::Manual,
        _ => return Err(sqlx::Error::Decode("unknown shift source".into())),
    };
    Ok((
        row.try_get("id")?,
        Stored {
            fields: Fields {
                workplace_id: row.try_get("workplace_id")?,
                start: row.try_get("start_utc")?,
                end: row.try_get("end_utc")?,
                break_minutes: row.try_get("break_minutes")?,
                source,
                note: row.try_get("note")?,
            },
            updated_at: row.try_get("updated_at")?,
            deleted: row.try_get("deleted")?,
        },
    ))
}

async fn load(conn: &mut SqliteConnection, id: &str) -> Result<Option<Stored>, sqlx::Error> {
    let row = sqlx::query(concat!(select_shift!(), " WHERE id = ?1"))
        .bind(id)
        .fetch_optional(conn)
        .await?;
    row.as_ref()
        .map(row_fields)
        .transpose()
        .map(|o| o.map(|(_, s)| s))
}

async fn open_shift_id(
    conn: &mut SqliteConnection,
    except: &str,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT id FROM shift WHERE end_utc IS NULL AND deleted_at IS NULL AND id <> ?1",
    )
    .bind(except)
    .fetch_optional(conn)
    .await
}

fn validate_id(raw: &str) -> Result<(), ApiError> {
    if is_uuid_v4(raw) {
        Ok(())
    } else {
        Err(ApiError::InvalidInput("invalid_id"))
    }
}

impl ShiftInput {
    fn validate(self, path_id: &str, now: i64) -> Result<Fields, ApiError> {
        if self.id.as_deref().is_some_and(|id| id != path_id) {
            return Err(ApiError::InvalidInput("id_mismatch"));
        }
        let start =
            parse_instant(&self.start_utc).ok_or(ApiError::InvalidInput("invalid_instant"))?;
        if !(MIN_INSTANT..=now.saturating_add(MAX_FUTURE_SECS)).contains(&start) {
            return Err(ApiError::InvalidInput("invalid_instant"));
        }
        let end = match self.end_utc.as_deref() {
            None => None,
            Some(raw) => Some(parse_instant(raw).ok_or(ApiError::InvalidInput("invalid_instant"))?),
        };
        if let Some(end) = end {
            if end <= start {
                return Err(ApiError::InvalidInput("invalid_range"));
            }
            if end - start > MAX_SHIFT_SECS {
                return Err(ApiError::InvalidInput("shift_too_long"));
            }
        }
        if !(0..=MAX_BREAK_MINUTES).contains(&self.break_minutes)
            || end.is_some_and(|e| self.break_minutes * 60 > e - start)
        {
            return Err(ApiError::InvalidInput("break_too_long"));
        }
        let note = self.note.filter(|n| !n.trim().is_empty());
        if note
            .as_ref()
            .is_some_and(|n| n.chars().count() > MAX_NOTE_CHARS)
        {
            return Err(ApiError::InvalidInput("invalid_note"));
        }
        Ok(Fields {
            workplace_id: self.workplace_id,
            start,
            end,
            break_minutes: self.break_minutes,
            source: self.source,
            note,
        })
    }
}

fn is_open_shift_violation(err: &sqlx::Error) -> bool {
    matches!(err, sqlx::Error::Database(d) if d.is_unique_violation() && d.message().contains("shift_one_open"))
}

/// `PUT /api/shifts/{id}` → 201 `Shift` (created) or 200 `Shift` (updated or unchanged).
pub async fn put(
    State(state): State<AppState>,
    Path(id): Path<String>,
    ApiJson(body): ApiJson<ShiftInput>,
) -> Result<Response, ApiError> {
    validate_id(&id)?;
    let now = state.clock.now();
    let new = body.validate(&id, now)?;
    let mut tx = state.pool.begin().await?;
    if !workplaces::exists(&mut *tx, new.workplace_id).await? {
        return Err(ApiError::InvalidInput("unknown_workplace"));
    }
    let existing = load(&mut tx, &id).await?;
    if let Some(old) = &existing {
        if old.deleted {
            return Err(ApiError::ShiftDeleted);
        }
        let stale_start_replay = old.fields.end.is_some() && new.end.is_none();
        if stale_start_replay || old.fields == new {
            return Ok(Json(to_shift(&id, &old.fields, old.updated_at)).into_response());
        }
    }
    if new.end.is_none()
        && let Some(open) = open_shift_id(&mut tx, &id).await?
    {
        return Err(ApiError::OpenShiftExists {
            open_shift_id: open,
        });
    }

    let write = if existing.is_some() {
        sqlx::query(
            "UPDATE shift SET workplace_id = ?1, start_utc = ?2, end_utc = ?3, break_minutes = ?4, \
             source = ?5, note = ?6, updated_at = max(?7, created_at) WHERE id = ?8",
        )
    } else {
        sqlx::query(
            "INSERT INTO shift (workplace_id, start_utc, end_utc, break_minutes, source, note, \
             created_at, updated_at, id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7, ?8)",
        )
    };
    let result = write
        .bind(new.workplace_id)
        .bind(new.start)
        .bind(new.end)
        .bind(new.break_minutes)
        .bind(new.source.as_str())
        .bind(&new.note)
        .bind(now)
        .bind(&id)
        .execute(&mut *tx)
        .await;
    if let Err(err) = result {
        if is_open_shift_violation(&err) {
            drop(tx);
            let mut conn = state.pool.acquire().await?;
            let open = open_shift_id(&mut conn, &id).await?.unwrap_or_default();
            return Err(ApiError::OpenShiftExists {
                open_shift_id: open,
            });
        }
        return Err(err.into());
    }
    let stored = load(&mut tx, &id).await?.ok_or(ApiError::Internal)?;
    let after = to_shift(&id, &stored.fields, stored.updated_at);
    audit::record(
        &mut *tx,
        audit::Entry {
            at: now,
            entity: "shift",
            entity_id: Some(id.clone()),
            action: if existing.is_some() {
                "update"
            } else {
                "create"
            },
            before: existing
                .as_ref()
                .and_then(|o| serde_json::to_value(to_shift(&id, &o.fields, o.updated_at)).ok()),
            after: serde_json::to_value(&after).ok(),
        },
    )
    .await?;
    tx.commit().await?;
    let status = if existing.is_some() {
        StatusCode::OK
    } else {
        StatusCode::CREATED
    };
    Ok((status, Json(after)).into_response())
}

/// `DELETE /api/shifts/{id}` → 204. Soft delete; idempotent, also for an id never seen.
pub async fn delete(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    validate_id(&id)?;
    let now = state.clock.now();
    let mut tx = state.pool.begin().await?;
    if let Some(old) = load(&mut tx, &id).await?
        && !old.deleted
    {
        {
            sqlx::query(
                "UPDATE shift SET deleted_at = max(?1, created_at), updated_at = max(?1, created_at) \
                 WHERE id = ?2",
            )
            .bind(now)
            .bind(&id)
            .execute(&mut *tx)
            .await?;
            audit::record(
                &mut *tx,
                audit::Entry {
                    at: now,
                    entity: "shift",
                    entity_id: Some(id.clone()),
                    action: "delete",
                    before: serde_json::to_value(to_shift(&id, &old.fields, old.updated_at)).ok(),
                    after: None,
                },
            )
            .await?;
        }
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// `GET /api/shifts?from=YYYY-MM-DD&to=YYYY-MM-DD` → shifts whose start falls on those
/// Asia/Jerusalem dates (inclusive), oldest first. At most 366 days.
pub async fn list(
    State(state): State<AppState>,
    RawQuery(query): RawQuery,
) -> Result<Json<Vec<Shift>>, ApiError> {
    let bad = || ApiError::InvalidInput("invalid_query");
    let from = query_param(query.as_deref(), "from")
        .and_then(parse_date)
        .ok_or_else(bad)?;
    let to = query_param(query.as_deref(), "to")
        .and_then(parse_date)
        .ok_or_else(bad)?;
    if to < from {
        return Err(bad());
    }
    let lo = local_midnight(from).ok_or_else(bad)?;
    let hi = to
        .tomorrow()
        .ok()
        .and_then(local_midnight)
        .ok_or_else(bad)?;
    if hi - lo > (MAX_RANGE_DAYS + 1) * 86_400 {
        return Err(bad());
    }
    let rows = sqlx::query(concat!(
        select_shift!(),
        " WHERE deleted_at IS NULL AND start_utc >= ?1 AND start_utc < ?2 ORDER BY start_utc, id"
    ))
    .bind(lo)
    .bind(hi)
    .fetch_all(&state.pool)
    .await?;
    let out = rows
        .iter()
        .map(|r| row_fields(r).map(|(id, s)| to_shift(&id, &s.fields, s.updated_at)))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Json(out))
}

/// `GET /api/shifts/open` → the open shift, or `null`.
pub async fn open(State(state): State<AppState>) -> Result<Json<Option<Shift>>, ApiError> {
    let row = sqlx::query(concat!(
        select_shift!(),
        " WHERE end_utc IS NULL AND deleted_at IS NULL"
    ))
    .fetch_optional(&state.pool)
    .await?;
    let shift = row
        .as_ref()
        .map(row_fields)
        .transpose()?
        .map(|(id, s)| to_shift(&id, &s.fields, s.updated_at));
    Ok(Json(shift))
}

#[cfg(test)]
mod tests {
    use super::is_uuid_v4;

    #[test]
    fn uuid_v4_shape() {
        assert!(is_uuid_v4("3f2b8c1e-9a4d-4e6f-8b7a-1c2d3e4f5a6b"));
        for bad in [
            "3F2B8C1E-9A4D-4E6F-8B7A-1C2D3E4F5A6B",
            "3f2b8c1e-9a4d-1e6f-8b7a-1c2d3e4f5a6b",
            "3f2b8c1e-9a4d-4e6f-cb7a-1c2d3e4f5a6b",
            "3f2b8c1e9a4d4e6f8b7a1c2d3e4f5a6b",
            "",
        ] {
            assert!(!is_uuid_v4(bad), "{bad}");
        }
    }
}
