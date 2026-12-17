//! HTTP routes. `/api/health`, `/api/auth/login` and `/api/auth/recover` are public; every other
//! route goes in the `private` router behind the session middleware (401 without a valid cookie).
//! Every request first passes the origin-secret check (`origin.rs`, ADR-0002) when configured.

use axum::extract::{DefaultBodyLimit, State};
use axum::http::StatusCode;
use axum::middleware::from_fn_with_state;
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use serde::Serialize;

use crate::auth::handlers;
use crate::{
    AppState, bonuses, day_marks, estimate, export, holidays, origin, pdf, shifts, tax_profile,
    totals, travel, workplaces,
};

/// Largest accepted import body (a JSON export of many years stays far below it).
const IMPORT_MAX_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Health {
    pub status: &'static str,
}

/// Builds the application router.
pub fn router(state: AppState) -> Router {
    let private = Router::new()
        .route("/api/auth/logout", post(handlers::logout))
        .route("/api/auth/logout-all", post(handlers::logout_all))
        .route("/api/auth/me", get(handlers::me))
        .route("/api/auth/change-password", post(handlers::change_password))
        .route(
            "/api/workplaces",
            get(workplaces::list).post(workplaces::create),
        )
        .route("/api/workplaces/{id}", put(workplaces::update))
        .route("/api/workplaces/{id}/archive", post(workplaces::archive))
        .route(
            "/api/workplaces/{id}/unarchive",
            post(workplaces::unarchive),
        )
        .route(
            "/api/workplaces/{id}/rates",
            get(workplaces::list_rates).post(workplaces::put_rate),
        )
        .route(
            "/api/workplaces/{id}/rates/{effective_from}",
            delete(workplaces::delete_rate).patch(workplaces::patch_rate),
        )
        .route(
            "/api/workplaces/{id}/travel",
            get(travel::list).post(travel::post),
        )
        .route(
            "/api/workplaces/{id}/travel/{effective_from}",
            delete(travel::delete).patch(travel::patch),
        )
        .route("/api/minimum-wage", get(workplaces::get_minimum_wage))
        .route("/api/tax-profile", get(tax_profile::list))
        .route(
            "/api/tax-profile/{year}",
            get(tax_profile::get).put(tax_profile::put),
        )
        .route("/api/bonuses", get(bonuses::list).post(bonuses::create))
        .route(
            "/api/bonuses/{id}",
            put(bonuses::update).delete(bonuses::delete),
        )
        .route(
            "/api/day-marks",
            get(day_marks::list).post(day_marks::create),
        )
        .route(
            "/api/day-marks/{id}",
            put(day_marks::update).delete(day_marks::delete),
        )
        .route("/api/shifts", get(shifts::list))
        .route("/api/shifts/open", get(shifts::open))
        .route("/api/shifts/{id}", put(shifts::put).delete(shifts::delete))
        .route("/api/holidays", get(holidays::list))
        .route("/api/totals", get(totals::get))
        .route("/api/estimate", get(estimate::month))
        .route("/api/estimate/year", get(estimate::year))
        .route("/api/months/{month}/pdf", get(pdf::month))
        .route("/api/export", get(export::export))
        .route(
            "/api/import",
            post(export::import).layer(DefaultBodyLimit::max(IMPORT_MAX_BYTES)),
        )
        .route_layer(from_fn_with_state(state.clone(), handlers::require_session));

    Router::new()
        .route("/api/health", get(health))
        .route("/api/auth/login", post(handlers::login))
        .route("/api/auth/recover", post(handlers::recover))
        .merge(private)
        .layer(from_fn_with_state(
            state.origin_secrets.clone(),
            origin::require_origin,
        ))
        .with_state(state)
}

/// `GET /api/health`: `200 {"status":"ok"}` when the database answers, otherwise
/// `503 {"status":"unavailable"}`. Unauthenticated by design (container health check);
/// it reveals nothing beyond liveness.
async fn health(State(state): State<AppState>) -> (StatusCode, Json<Health>) {
    match sqlx::query("SELECT 1").execute(&state.pool).await {
        Ok(_) => (StatusCode::OK, Json(Health { status: "ok" })),
        Err(err) => {
            tracing::error!(error = %err, "health check: database query failed");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(Health {
                    status: "unavailable",
                }),
            )
        }
    }
}
