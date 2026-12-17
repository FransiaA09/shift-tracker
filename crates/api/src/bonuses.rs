//! `/api/bonuses*` (T3.2, D4): one-off bonuses per workplace and month, counted in that month's
//! income. Deletion is soft (`deleted_at`), like shifts.

#![allow(clippy::missing_errors_doc)]

use axum::Json;
use axum::extract::{Path, RawQuery, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use sqlx::{Row, SqliteConnection};

use crate::auth::handlers::{ApiError, ApiJson};
use crate::time::{format_date, format_month, parse_date, parse_month, query_param};
use crate::workplaces::{self, valid_year};
use crate::{AppState, audit};

/// Upper bound on one bonus (input sanity only): ₪1,000,000.
const MAX_BONUS_AGOROT: i64 = 100_000_000;
const MAX_NOTE_CHARS: usize = 2000;

#[derive(Debug, Clone, Serialize)]
pub struct Bonus {
    pub id: i64,
    pub workplace_id: i64,
    /// `YYYY-MM`: the month whose income the bonus belongs to.
    pub month: String,
    /// Optional payment date inside `month`.
    pub paid_on: Option<String>,
    pub amount_agorot: i64,
    pub note: Option<String>,
}

/// Body of `POST /api/bonuses` and `PUT /api/bonuses/{id}`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BonusInput {
    pub workplace_id: i64,
    pub month: String,
    #[serde(default)]
    pub paid_on: Option<String>,
    pub amount_agorot: i64,
    #[serde(default)]
    pub note: Option<String>,
}

struct Valid {
    workplace_id: i64,
    month: String,
    paid_on: Option<String>,
    amount_agorot: i64,
    note: Option<String>,
}

impl BonusInput {
    fn validate(self) -> Result<Valid, ApiError> {
        let first = parse_month(&self.month)
            .filter(|d| valid_year(*d))
            .ok_or(ApiError::InvalidInput("invalid_month"))?;
        let month = format_month(first);
        let paid_on = match self.paid_on.as_deref() {
            None => None,
            Some(raw) => {
                let d = parse_date(raw)
                    .filter(|d| d.year() == first.year() && d.month() == first.month())
                    .ok_or(ApiError::InvalidInput("invalid_date"))?;
                Some(format_date(d))
            }
        };
        if !(1..=MAX_BONUS_AGOROT).contains(&self.amount_agorot) {
            return Err(ApiError::InvalidInput("invalid_amount"));
        }
        let note = self.note.filter(|n| !n.trim().is_empty());
        if note
            .as_ref()
            .is_some_and(|n| n.chars().count() > MAX_NOTE_CHARS)
        {
            return Err(ApiError::InvalidInput("invalid_note"));
        }
        Ok(Valid {
            workplace_id: self.workplace_id,
            month,
            paid_on,
            amount_agorot: self.amount_agorot,
            note,
        })
    }
}

fn parse_id(raw: &str) -> Result<i64, ApiError> {
    raw.parse::<i64>()
        .ok()
        .filter(|id| *id > 0)
        .ok_or(ApiError::NotFound("bonus_not_found"))
}

/// The shared column list, as a macro so queries stay `&'static str` (`concat!`).
macro_rules! select_bonus {
    () => {
        "SELECT id, workplace_id, month, paid_on, amount_agorot, note, \
         deleted_at IS NOT NULL AS deleted FROM bonus"
    };
}

fn from_row(row: &sqlx::sqlite::SqliteRow) -> Result<Bonus, sqlx::Error> {
    Ok(Bonus {
        id: row.try_get("id")?,
        workplace_id: row.try_get("workplace_id")?,
        month: row.try_get("month")?,
        paid_on: row.try_get("paid_on")?,
        amount_agorot: row.try_get("amount_agorot")?,
        note: row.try_get("note")?,
    })
}

/// The bonus and whether it is deleted, or `None`.
async fn load(conn: &mut SqliteConnection, id: i64) -> Result<Option<(Bonus, bool)>, sqlx::Error> {
    let row = sqlx::query(concat!(select_bonus!(), " WHERE id = ?1"))
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?;
    row.map(|r| Ok((from_row(&r)?, r.try_get("deleted")?)))
        .transpose()
}

fn snapshot(b: &Bonus) -> Option<serde_json::Value> {
    serde_json::to_value(b).ok()
}

/// `GET /api/bonuses[?month=YYYY-MM | ?year=YYYY][&workplace_id=N]` → `Bonus[]` (not
/// deleted), by month, workplace and id.
pub async fn list(
    State(state): State<AppState>,
    RawQuery(query): RawQuery,
) -> Result<Json<Vec<Bonus>>, ApiError> {
    let q = query.as_deref();
    let bad = || ApiError::InvalidInput("invalid_query");
    let month = query_param(q, "month")
        .map(|m| parse_month(m).map(format_month).ok_or_else(bad))
        .transpose()?;
    let year = query_param(q, "year")
        .map(|y| {
            y.parse::<i64>()
                .ok()
                .filter(|y| (1950..=2100).contains(y))
                .ok_or_else(bad)
        })
        .transpose()?;
    let workplace = query_param(q, "workplace_id")
        .map(|w| w.parse::<i64>().ok().filter(|w| *w > 0).ok_or_else(bad))
        .transpose()?;
    let rows = sqlx::query(concat!(
        select_bonus!(),
        " WHERE deleted_at IS NULL AND (?1 IS NULL OR month = ?1) \
         AND (?2 IS NULL OR substr(month, 1, 4) = printf('%04d', ?2)) \
         AND (?3 IS NULL OR workplace_id = ?3) ORDER BY month, workplace_id, id"
    ))
    .bind(month)
    .bind(year)
    .bind(workplace)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(rows.iter().map(from_row).collect::<Result<_, _>>()?))
}

/// `POST /api/bonuses` → 201 `Bonus`.
pub async fn create(
    State(state): State<AppState>,
    ApiJson(body): ApiJson<BonusInput>,
) -> Result<Response, ApiError> {
    let v = body.validate()?;
    let now = state.clock.now();
    let mut tx = state.pool.begin().await?;
    if !workplaces::exists(&mut *tx, v.workplace_id).await? {
        return Err(ApiError::InvalidInput("unknown_workplace"));
    }
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO bonus (workplace_id, month, paid_on, amount_agorot, note, created_at, \
         updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6) RETURNING id",
    )
    .bind(v.workplace_id)
    .bind(&v.month)
    .bind(&v.paid_on)
    .bind(v.amount_agorot)
    .bind(&v.note)
    .bind(now)
    .fetch_one(&mut *tx)
    .await?;
    let (bonus, _) = load(&mut tx, id).await?.ok_or(ApiError::Internal)?;
    audit::record(
        &mut *tx,
        audit::Entry {
            at: now,
            entity: "bonus",
            entity_id: Some(id.to_string()),
            action: "create",
            before: None,
            after: snapshot(&bonus),
        },
    )
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(bonus)).into_response())
}

/// `PUT /api/bonuses/{id}` (same body as create) → 200 `Bonus`; idempotent full replace.
/// 404 `bonus_not_found` for an unknown or deleted id.
pub async fn update(
    State(state): State<AppState>,
    Path(raw_id): Path<String>,
    ApiJson(body): ApiJson<BonusInput>,
) -> Result<Json<Bonus>, ApiError> {
    let id = parse_id(&raw_id)?;
    let v = body.validate()?;
    let now = state.clock.now();
    let mut tx = state.pool.begin().await?;
    let Some((before, false)) = load(&mut tx, id).await? else {
        return Err(ApiError::NotFound("bonus_not_found"));
    };
    if !workplaces::exists(&mut *tx, v.workplace_id).await? {
        return Err(ApiError::InvalidInput("unknown_workplace"));
    }
    let unchanged = before.workplace_id == v.workplace_id
        && before.month == v.month
        && before.paid_on == v.paid_on
        && before.amount_agorot == v.amount_agorot
        && before.note == v.note;
    if unchanged {
        return Ok(Json(before));
    }
    sqlx::query(
        "UPDATE bonus SET workplace_id = ?1, month = ?2, paid_on = ?3, amount_agorot = ?4, \
         note = ?5, updated_at = max(?6, created_at) WHERE id = ?7",
    )
    .bind(v.workplace_id)
    .bind(&v.month)
    .bind(&v.paid_on)
    .bind(v.amount_agorot)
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
            entity: "bonus",
            entity_id: Some(id.to_string()),
            action: "update",
            before: snapshot(&before),
            after: snapshot(&after),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(after))
}

/// `DELETE /api/bonuses/{id}` → 204 (soft delete; idempotent for an already deleted bonus),
/// 404 `bonus_not_found` for an id that never existed.
pub async fn delete(
    State(state): State<AppState>,
    Path(raw_id): Path<String>,
) -> Result<Response, ApiError> {
    let id = parse_id(&raw_id)?;
    let now = state.clock.now();
    let mut tx = state.pool.begin().await?;
    let Some((before, deleted)) = load(&mut tx, id).await? else {
        return Err(ApiError::NotFound("bonus_not_found"));
    };
    if !deleted {
        sqlx::query(
            "UPDATE bonus SET deleted_at = max(?1, created_at), updated_at = max(?1, created_at) \
             WHERE id = ?2",
        )
        .bind(now)
        .bind(id)
        .execute(&mut *tx)
        .await?;
        audit::record(
            &mut *tx,
            audit::Entry {
                at: now,
                entity: "bonus",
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
