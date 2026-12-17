//! `/api/tax-profile*` (T3.2/T3.3): the owner's credit points per tax year, in hundredths
//! (225 = 2.25 points). The point value and every other figure stay in `crates/rules/params`.

#![allow(clippy::missing_errors_doc)]

use axum::Json;
use axum::extract::{Path, State};
use serde::{Deserialize, Serialize};

use crate::auth::handlers::{ApiError, ApiJson};
use crate::{AppState, audit};

/// Upper bound on credit points, in hundredths (input sanity only).
const MAX_CREDIT_POINTS_HUNDREDTHS: i64 = 10_000;
/// Tax years the schema accepts (`tax_profile.tax_year` CHECK).
const YEARS: std::ops::RangeInclusive<i64> = 2000..=2100;

#[derive(Debug, Clone, Serialize)]
pub struct TaxProfile {
    pub tax_year: i64,
    /// Null when the owner has not entered the year yet.
    pub credit_points_hundredths: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaxProfileInput {
    /// Null clears the year's figure (back to "not entered").
    pub credit_points_hundredths: Option<i64>,
}

fn parse_year(raw: &str) -> Result<i64, ApiError> {
    raw.parse::<i64>()
        .ok()
        .filter(|y| raw.len() == 4 && YEARS.contains(y))
        .ok_or(ApiError::NotFound("not_found"))
}

/// `GET /api/tax-profile` → every stored year, oldest first.
pub async fn list(State(state): State<AppState>) -> Result<Json<Vec<TaxProfile>>, ApiError> {
    let rows: Vec<(i64, i64)> = sqlx::query_as(
        "SELECT tax_year, credit_points_hundredths FROM tax_profile ORDER BY tax_year",
    )
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|(tax_year, points)| TaxProfile {
                tax_year,
                credit_points_hundredths: Some(points),
            })
            .collect(),
    ))
}

/// `GET /api/tax-profile/{year}` → the year's profile (`credit_points_hundredths` null when
/// not entered).
pub async fn get(
    State(state): State<AppState>,
    Path(raw_year): Path<String>,
) -> Result<Json<TaxProfile>, ApiError> {
    let tax_year = parse_year(&raw_year)?;
    let points: Option<i64> =
        sqlx::query_scalar("SELECT credit_points_hundredths FROM tax_profile WHERE tax_year = ?1")
            .bind(tax_year)
            .fetch_optional(&state.pool)
            .await?;
    Ok(Json(TaxProfile {
        tax_year,
        credit_points_hundredths: points,
    }))
}

/// `PUT /api/tax-profile/{year}` `{credit_points_hundredths}` → 200 `TaxProfile`. Idempotent
/// upsert; audited only when the value changes.
pub async fn put(
    State(state): State<AppState>,
    Path(raw_year): Path<String>,
    ApiJson(body): ApiJson<TaxProfileInput>,
) -> Result<Json<TaxProfile>, ApiError> {
    let tax_year = parse_year(&raw_year)?;
    let now = state.clock.now();
    let Some(points) = body.credit_points_hundredths else {
        clear(&state, tax_year, now).await?;
        return Ok(Json(TaxProfile {
            tax_year,
            credit_points_hundredths: None,
        }));
    };
    if !(0..=MAX_CREDIT_POINTS_HUNDREDTHS).contains(&points) {
        return Err(ApiError::InvalidInput("invalid_credit_points"));
    }
    let mut tx = state.pool.begin().await?;
    let before: Option<i64> =
        sqlx::query_scalar("SELECT credit_points_hundredths FROM tax_profile WHERE tax_year = ?1")
            .bind(tax_year)
            .fetch_optional(&mut *tx)
            .await?;
    if before != Some(points) {
        sqlx::query(
            "INSERT INTO tax_profile (tax_year, credit_points_hundredths, created_at, updated_at) \
             VALUES (?1, ?2, ?3, ?3) ON CONFLICT (tax_year) DO UPDATE SET \
             credit_points_hundredths = excluded.credit_points_hundredths, \
             updated_at = max(excluded.updated_at, created_at)",
        )
        .bind(tax_year)
        .bind(points)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        audit::record(
            &mut *tx,
            audit::Entry {
                at: now,
                entity: "tax_profile",
                entity_id: Some(tax_year.to_string()),
                action: if before.is_some() { "update" } else { "create" },
                before: before.map(|p| serde_json::json!({ "credit_points_hundredths": p })),
                after: Some(serde_json::json!({ "credit_points_hundredths": points })),
            },
        )
        .await?;
    }
    tx.commit().await?;
    Ok(Json(TaxProfile {
        tax_year,
        credit_points_hundredths: Some(points),
    }))
}

/// Removes the year's credit points (idempotent).
async fn clear(state: &AppState, tax_year: i64, now: i64) -> Result<(), ApiError> {
    let mut tx = state.pool.begin().await?;
    let before: Option<i64> =
        sqlx::query_scalar("SELECT credit_points_hundredths FROM tax_profile WHERE tax_year = ?1")
            .bind(tax_year)
            .fetch_optional(&mut *tx)
            .await?;
    if let Some(p) = before {
        sqlx::query("DELETE FROM tax_profile WHERE tax_year = ?1")
            .bind(tax_year)
            .execute(&mut *tx)
            .await?;
        audit::record(
            &mut *tx,
            audit::Entry {
                at: now,
                entity: "tax_profile",
                entity_id: Some(tax_year.to_string()),
                action: "delete",
                before: Some(serde_json::json!({ "credit_points_hundredths": p })),
                after: None,
            },
        )
        .await?;
    }
    tx.commit().await?;
    Ok(())
}
