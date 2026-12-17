//! `/api/day-marks*` (T4.1, owner scope 2026-12-17): mark a calendar day as vacation or sick.
//! A mark is a note on the calendar only: it does not change pay and no balance is kept.
//! Deletion is soft (`deleted_at`), like shifts and bonuses.

#![allow(clippy::missing_errors_doc)]

use axum::Json;
use axum::extract::{Path, RawQuery, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use sqlx::{Row, SqliteConnection};

use crate::auth::handlers::{ApiError, ApiJson};
use crate::time::{format_date, parse_date, parse_month, query_param};
use crate::workplaces::{self, valid_year};
use crate::{AppState, audit};

const MAX_NOTE_CHARS: usize = 2000;
/// Longest list range, in days.
const MAX_RANGE_DAYS: i32 = 366;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Vacation,
    Sick,
}

impl Kind {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Vacation => "vacation",
            Self::Sick => "sick",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        match s {
            "vacation" => Some(Self::Vacation),
            "sick" => Some(Self::Sick),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DayMark {
    pub id: i64,
    pub date: String,
    /// Null: not tied to a workplace.
    pub workplace_id: Option<i64>,
    pub kind: Kind,
    pub note: Option<String>,
}

/// Body of `POST /api/day-marks` and `PUT /api/day-marks/{id}`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DayMarkInput {
    pub date: String,
    #[serde(default)]
    pub workplace_id: Option<i64>,
    pub kind: Kind,
    #[serde(default)]
    pub note: Option<String>,
}

struct Valid {
    date: String,
    workplace_id: Option<i64>,
    kind: Kind,
    note: Option<String>,
}

impl DayMarkInput {
    fn validate(self) -> Result<Valid, ApiError> {
        let date = parse_date(&self.date)
            .filter(|d| valid_year(*d))
            .ok_or(ApiError::InvalidInput("invalid_date"))?;
        let note = self.note.filter(|n| !n.trim().is_empty());
        if note
            .as_ref()
            .is_some_and(|n| n.chars().count() > MAX_NOTE_CHARS)
        {
            return Err(ApiError::InvalidInput("invalid_note"));
        }
        Ok(Valid {
            date: format_date(date),
            workplace_id: self.workplace_id,
            kind: self.kind,
            note,
        })
    }
}

fn parse_id(raw: &str) -> Result<i64, ApiError> {
    raw.parse::<i64>()
        .ok()
        .filter(|id| *id > 0)
        .ok_or(ApiError::NotFound("day_mark_not_found"))
}

macro_rules! select_mark {
    () => {
        "SELECT id, date, workplace_id, kind, note, deleted_at IS NOT NULL AS deleted FROM day_mark"
    };
}

fn from_row(row: &sqlx::sqlite::SqliteRow) -> Result<DayMark, sqlx::Error> {
    let kind: String = row.try_get("kind")?;
    Ok(DayMark {
        id: row.try_get("id")?,
        date: row.try_get("date")?,
        workplace_id: row.try_get("workplace_id")?,
        kind: Kind::parse(&kind).ok_or_else(|| sqlx::Error::Decode("unknown kind".into()))?,
        note: row.try_get("note")?,
    })
}

async fn load(
    conn: &mut SqliteConnection,
    id: i64,
) -> Result<Option<(DayMark, bool)>, sqlx::Error> {
    let row = sqlx::query(concat!(select_mark!(), " WHERE id = ?1"))
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?;
    row.map(|r| Ok((from_row(&r)?, r.try_get("deleted")?)))
        .transpose()
}

/// The live mark with the same (date, workplace, kind), other than `except`.
async fn twin(
    conn: &mut SqliteConnection,
    v: &Valid,
    except: i64,
) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT id FROM day_mark WHERE deleted_at IS NULL AND date = ?1 \
         AND workplace_id IS ?2 AND kind = ?3 AND id <> ?4",
    )
    .bind(&v.date)
    .bind(v.workplace_id)
    .bind(v.kind.as_str())
    .bind(except)
    .fetch_optional(conn)
    .await
}

async fn check_workplace(conn: &mut SqliteConnection, v: &Valid) -> Result<(), ApiError> {
    if let Some(w) = v.workplace_id
        && !workplaces::exists(&mut *conn, w).await?
    {
        return Err(ApiError::InvalidInput("unknown_workplace"));
    }
    Ok(())
}

fn snapshot(m: &DayMark) -> Option<serde_json::Value> {
    serde_json::to_value(m).ok()
}

/// `GET /api/day-marks?month=YYYY-MM` (or `?from=YYYY-MM-DD&to=YYYY-MM-DD`, at most 366 days)
/// → `DayMark[]` (not deleted), by date, workplace, id.
pub async fn list(
    State(state): State<AppState>,
    RawQuery(query): RawQuery,
) -> Result<Json<Vec<DayMark>>, ApiError> {
    let q = query.as_deref();
    let bad = || ApiError::InvalidInput("invalid_query");
    let (from, to) = if let Some(m) = query_param(q, "month") {
        let first = parse_month(m).ok_or_else(bad)?;
        (first, first.last_of_month())
    } else {
        let from = query_param(q, "from")
            .and_then(parse_date)
            .ok_or_else(bad)?;
        let to = query_param(q, "to").and_then(parse_date).ok_or_else(bad)?;
        let days = to.since(from).map_err(|_| bad())?.get_days();
        if to < from || days >= MAX_RANGE_DAYS {
            return Err(bad());
        }
        (from, to)
    };
    let rows = sqlx::query(concat!(
        select_mark!(),
        " WHERE deleted_at IS NULL AND date BETWEEN ?1 AND ?2 \
         ORDER BY date, ifnull(workplace_id, 0), id"
    ))
    .bind(format_date(from))
    .bind(format_date(to))
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(rows.iter().map(from_row).collect::<Result<_, _>>()?))
}

/// `POST /api/day-marks` → 201 `DayMark`; a live mark with the same date, workplace and kind is
/// updated in place instead (200; a replay is safe).
pub async fn create(
    State(state): State<AppState>,
    ApiJson(body): ApiJson<DayMarkInput>,
) -> Result<Response, ApiError> {
    let v = body.validate()?;
    let now = state.clock.now();
    let mut tx = state.pool.begin().await?;
    check_workplace(&mut tx, &v).await?;
    if let Some(id) = twin(&mut tx, &v, 0).await? {
        drop(tx);
        let mark = write(&state, id, v).await?;
        return Ok(Json(mark).into_response());
    }
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO day_mark (date, workplace_id, kind, note, created_at, updated_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?5) RETURNING id",
    )
    .bind(&v.date)
    .bind(v.workplace_id)
    .bind(v.kind.as_str())
    .bind(&v.note)
    .bind(now)
    .fetch_one(&mut *tx)
    .await?;
    let (mark, _) = load(&mut tx, id).await?.ok_or(ApiError::Internal)?;
    audit::record(
        &mut *tx,
        audit::Entry {
            at: now,
            entity: "day_mark",
            entity_id: Some(id.to_string()),
            action: "create",
            before: None,
            after: snapshot(&mark),
        },
    )
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(mark)).into_response())
}

/// Full replace of mark `id`; unchanged input writes nothing.
async fn write(state: &AppState, id: i64, v: Valid) -> Result<DayMark, ApiError> {
    let now = state.clock.now();
    let mut tx = state.pool.begin().await?;
    let Some((before, false)) = load(&mut tx, id).await? else {
        return Err(ApiError::NotFound("day_mark_not_found"));
    };
    check_workplace(&mut tx, &v).await?;
    if twin(&mut tx, &v, id).await?.is_some() {
        return Err(ApiError::Conflict("day_mark_exists"));
    }
    if before.date == v.date
        && before.workplace_id == v.workplace_id
        && before.kind == v.kind
        && before.note == v.note
    {
        return Ok(before);
    }
    sqlx::query(
        "UPDATE day_mark SET date = ?1, workplace_id = ?2, kind = ?3, note = ?4, \
         updated_at = max(?5, created_at) WHERE id = ?6",
    )
    .bind(&v.date)
    .bind(v.workplace_id)
    .bind(v.kind.as_str())
    .bind(&v.note)
    .bind(now)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    let (after, _) = load(&mut tx, id).await?.ok_or(ApiError::Internal)?;
    audit::record(
        &mut *tx,
        audit::Entry {
            at: now,
            entity: "day_mark",
            entity_id: Some(id.to_string()),
            action: "update",
            before: snapshot(&before),
            after: snapshot(&after),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(after)
}

/// `PUT /api/day-marks/{id}` (same body) → 200 `DayMark`. 404 `day_mark_not_found`; 409
/// `day_mark_exists` when another live mark has the same date, workplace and kind.
pub async fn update(
    State(state): State<AppState>,
    Path(raw_id): Path<String>,
    ApiJson(body): ApiJson<DayMarkInput>,
) -> Result<Json<DayMark>, ApiError> {
    let id = parse_id(&raw_id)?;
    let v = body.validate()?;
    write(&state, id, v).await.map(Json)
}

/// `DELETE /api/day-marks/{id}` → 204 (soft delete, idempotent); 404 for an id never seen.
pub async fn delete(
    State(state): State<AppState>,
    Path(raw_id): Path<String>,
) -> Result<Response, ApiError> {
    let id = parse_id(&raw_id)?;
    let now = state.clock.now();
    let mut tx = state.pool.begin().await?;
    let Some((before, deleted)) = load(&mut tx, id).await? else {
        return Err(ApiError::NotFound("day_mark_not_found"));
    };
    if !deleted {
        sqlx::query(
            "UPDATE day_mark SET deleted_at = max(?1, created_at), \
             updated_at = max(?1, created_at) WHERE id = ?2",
        )
        .bind(now)
        .bind(id)
        .execute(&mut *tx)
        .await?;
        audit::record(
            &mut *tx,
            audit::Entry {
                at: now,
                entity: "day_mark",
                entity_id: Some(id.to_string()),
                action: "delete",
                before: snapshot(&before),
                after: None,
            },
        )
        .await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
