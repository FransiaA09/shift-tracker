//! `/api/workplaces/{id}/travel*` (T3.2): the fixed monthly travel amount per workplace, with
//! effective-from dates like the rate history. The amount for a month is the entry in force on
//! the month's last day; it counts only while the workplace's `travel_enabled` is on. Whether
//! it exceeds the statutory cap is for `crates/rules` (no cap appears here, rule 3).

#![allow(clippy::missing_errors_doc)]

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;

use crate::auth::handlers::{ApiError, ApiJson};
use crate::time::{format_date, parse_date};
use crate::workplaces::{self, MAX_TRAVEL_AGOROT, Workplace, parse_id, valid_year};
use crate::{AppState, audit};

/// One travel-history entry.
#[derive(Debug, Clone, Serialize)]
pub struct Travel {
    pub effective_from: String,
    pub monthly_amount_agorot: i64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TravelInput {
    pub effective_from: String,
    pub monthly_amount_agorot: i64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TravelPatch {
    pub monthly_amount_agorot: i64,
}

/// The entry in force on `date`: `(effective_from, monthly_amount_agorot)`.
pub(crate) async fn in_force(
    conn: &mut SqliteConnection,
    workplace_id: i64,
    date: Date,
) -> Result<Option<(Date, i64)>, sqlx::Error> {
    let row: Option<(String, i64)> = sqlx::query_as(
        "SELECT effective_from, monthly_amount_agorot FROM travel_history \
         WHERE workplace_id = ?1 AND effective_from <= ?2 ORDER BY effective_from DESC LIMIT 1",
    )
    .bind(workplace_id)
    .bind(format_date(date))
    .fetch_optional(&mut *conn)
    .await?;
    Ok(row.and_then(|(d, a)| parse_date(&d).map(|d| (d, a))))
}

/// Upserts the entry for `(workplace_id, date)` and audits a change. Returns the previous
/// amount at that date, if any. The caller checks that the workplace exists.
pub(crate) async fn write(
    conn: &mut SqliteConnection,
    workplace_id: i64,
    date: Date,
    amount: i64,
    now: i64,
) -> Result<Option<i64>, sqlx::Error> {
    let effective_from = format_date(date);
    let before: Option<i64> = sqlx::query_scalar(
        "SELECT monthly_amount_agorot FROM travel_history \
         WHERE workplace_id = ?1 AND effective_from = ?2",
    )
    .bind(workplace_id)
    .bind(&effective_from)
    .fetch_optional(&mut *conn)
    .await?;
    if before != Some(amount) {
        sqlx::query(
            "INSERT INTO travel_history (workplace_id, effective_from, monthly_amount_agorot, \
             created_at) VALUES (?1, ?2, ?3, ?4) ON CONFLICT (workplace_id, effective_from) \
             DO UPDATE SET monthly_amount_agorot = excluded.monthly_amount_agorot",
        )
        .bind(workplace_id)
        .bind(&effective_from)
        .bind(amount)
        .bind(now)
        .execute(&mut *conn)
        .await?;
        audit::record(
            &mut *conn,
            audit::Entry {
                at: now,
                entity: "travel_history",
                entity_id: Some(format!("{workplace_id}/{effective_from}")),
                action: if before.is_some() { "update" } else { "create" },
                before: before.map(|a| serde_json::json!({ "monthly_amount_agorot": a })),
                after: Some(serde_json::json!({
                    "effective_from": effective_from,
                    "monthly_amount_agorot": amount,
                })),
            },
        )
        .await?;
    }
    Ok(before)
}

fn check_amount(amount: i64) -> Result<(), ApiError> {
    if (0..=MAX_TRAVEL_AGOROT).contains(&amount) {
        Ok(())
    } else {
        Err(ApiError::InvalidInput("invalid_amount"))
    }
}

async fn write_and_load(
    state: &AppState,
    id: i64,
    date: Date,
    amount: i64,
    must_exist: bool,
) -> Result<Workplace, ApiError> {
    check_amount(amount)?;
    let now = state.clock.now();
    let today = workplaces::today(state)?;
    let mut tx = state.pool.begin().await?;
    if !workplaces::exists(&mut *tx, id).await? {
        return Err(ApiError::NotFound("workplace_not_found"));
    }
    if must_exist {
        let found: Option<i64> = sqlx::query_scalar(
            "SELECT 1 FROM travel_history WHERE workplace_id = ?1 AND effective_from = ?2",
        )
        .bind(id)
        .bind(format_date(date))
        .fetch_optional(&mut *tx)
        .await?;
        if found.is_none() {
            return Err(ApiError::NotFound("travel_not_found"));
        }
    }
    write(&mut tx, id, date, amount, now).await?;
    let wp = workplaces::load(&mut tx, id, today)
        .await?
        .ok_or(ApiError::Internal)?;
    tx.commit().await?;
    Ok(wp)
}

/// `GET /api/workplaces/{id}/travel` → `Travel[]`, oldest first.
pub async fn list(
    State(state): State<AppState>,
    Path(raw_id): Path<String>,
) -> Result<Json<Vec<Travel>>, ApiError> {
    let id = parse_id(&raw_id)?;
    if !workplaces::exists(&state.pool, id).await? {
        return Err(ApiError::NotFound("workplace_not_found"));
    }
    let rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT effective_from, monthly_amount_agorot FROM travel_history \
         WHERE workplace_id = ?1 ORDER BY effective_from",
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|(effective_from, monthly_amount_agorot)| Travel {
                effective_from,
                monthly_amount_agorot,
            })
            .collect(),
    ))
}

/// `POST /api/workplaces/{id}/travel` `{effective_from, monthly_amount_agorot}` → 201 with the
/// updated `Workplace`. Idempotent per date: posting an existing date replaces its amount.
pub async fn post(
    State(state): State<AppState>,
    Path(raw_id): Path<String>,
    ApiJson(body): ApiJson<TravelInput>,
) -> Result<Response, ApiError> {
    let id = parse_id(&raw_id)?;
    let date = parse_date(&body.effective_from)
        .filter(|d| valid_year(*d))
        .ok_or(ApiError::InvalidInput("invalid_date"))?;
    let wp = write_and_load(&state, id, date, body.monthly_amount_agorot, false).await?;
    Ok((StatusCode::CREATED, Json(wp)).into_response())
}

/// `PATCH /api/workplaces/{id}/travel/{effective_from}` `{monthly_amount_agorot}` → 200
/// `Workplace`, or 404 `travel_not_found`.
pub async fn patch(
    State(state): State<AppState>,
    Path((raw_id, raw_date)): Path<(String, String)>,
    ApiJson(body): ApiJson<TravelPatch>,
) -> Result<Json<Workplace>, ApiError> {
    let id = parse_id(&raw_id)?;
    let date = parse_date(&raw_date).ok_or(ApiError::NotFound("travel_not_found"))?;
    write_and_load(&state, id, date, body.monthly_amount_agorot, true)
        .await
        .map(Json)
}

/// `DELETE /api/workplaces/{id}/travel/{effective_from}` → 204, or 404 `travel_not_found`.
pub async fn delete(
    State(state): State<AppState>,
    Path((raw_id, raw_date)): Path<(String, String)>,
) -> Result<Response, ApiError> {
    let id = parse_id(&raw_id)?;
    let date = parse_date(&raw_date).ok_or(ApiError::NotFound("travel_not_found"))?;
    let effective_from = format_date(date);
    let now = state.clock.now();
    let mut tx = state.pool.begin().await?;
    let before: Option<i64> = sqlx::query_scalar(
        "DELETE FROM travel_history WHERE workplace_id = ?1 AND effective_from = ?2 \
         RETURNING monthly_amount_agorot",
    )
    .bind(id)
    .bind(&effective_from)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(before) = before else {
        return Err(ApiError::NotFound("travel_not_found"));
    };
    audit::record(
        &mut *tx,
        audit::Entry {
            at: now,
            entity: "travel_history",
            entity_id: Some(format!("{id}/{effective_from}")),
            action: "delete",
            before: Some(serde_json::json!({ "monthly_amount_agorot": before })),
            after: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
