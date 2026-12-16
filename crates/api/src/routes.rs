//! HTTP routes. `/api/health`, `/api/auth/login` and `/api/auth/recover` are public; every other
//! route goes in the `private` router behind the session middleware (401 without a valid cookie).

use axum::extract::State;
use axum::http::StatusCode;
use axum::middleware::from_fn_with_state;
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use serde::Serialize;

use crate::auth::handlers::{self, ApiError};
use crate::{AppState, holidays, shifts, workplaces};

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
            delete(workplaces::delete_rate),
        )
        .route("/api/minimum-wage", get(workplaces::get_minimum_wage))
        .route("/api/shifts", get(shifts::list))
        .route("/api/shifts/open", get(shifts::open))
        .route("/api/shifts/{id}", put(shifts::put).delete(shifts::delete))
        .route("/api/holidays", get(holidays::list))
        .route("/api/totals", get(totals))
        .route_layer(from_fn_with_state(state.clone(), handlers::require_session));

    Router::new()
        .route("/api/health", get(health))
        .route("/api/auth/login", post(handlers::login))
        .route("/api/auth/recover", post(handlers::recover))
        .merge(private)
        .with_state(state)
}

/// `GET /api/totals`: reserved for T2.6. TODO(T2.6): call the crates/rules hours and gross
/// engine once it lands; until then 501 `not_implemented`.
async fn totals() -> ApiError {
    ApiError::NotImplemented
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
