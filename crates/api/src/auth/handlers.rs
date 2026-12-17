//! `/api/auth/*` handlers and the session middleware (docs/api-contract.md, T1.3).
//!
//! Handlers return [`ApiError`], which renders as the JSON error body; the codes are listed there.

#![allow(clippy::missing_errors_doc)]

use axum::extract::rejection::JsonRejection;
use axum::extract::{FromRequest, Request, State};
use axum::http::header::{RETRY_AFTER, SET_COOKIE};
use axum::http::{HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::account::{self, User};
use super::password::{self, MAX_PASSWORD_BYTES};
use super::phrase::{self, Phrase};
use super::session::{self, Session};
use super::token;
use crate::{AppState, audit};

/// Longest username accepted on input (the schema allows 64 characters).
const MAX_USERNAME_BYTES: usize = 256;
/// Longest recovery-phrase input accepted before normalisation.
const MAX_PHRASE_BYTES: usize = 256;

/// JSON error body: `{"error": "<code>", "message": "<english>"}`.
#[derive(Debug, Serialize)]
pub struct ErrorBody {
    pub error: &'static str,
    pub message: &'static str,
    /// Only on `409 open_shift_exists`: the id of the shift that is already open.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open_shift_id: Option<String>,
}

/// Errors returned by the API. Never carries a submitted value.
#[derive(Debug)]
pub enum ApiError {
    InvalidInput(&'static str),
    UnsupportedMediaType,
    InvalidCredentials,
    TooManyAttempts {
        retry_after_secs: i64,
    },
    Unauthenticated {
        clear_cookie: bool,
    },
    WrongPassword,
    /// 404 with the given code.
    NotFound(&'static str),
    /// 409: a second open shift would exist; carries the open shift's id.
    OpenShiftExists {
        open_shift_id: String,
    },
    /// 410: the shift was deleted; a replayed PUT must not bring it back.
    ShiftDeleted,
    /// 409 with the given code (state conflicts such as `month_closed`).
    Conflict(&'static str),
    Internal,
}

fn message(code: &str) -> &'static str {
    match code {
        "invalid_body" => "request body is not valid JSON for this endpoint",
        "invalid_username" => "username is empty or too long",
        "invalid_password" => "password is empty or too long",
        "invalid_recovery_phrase" => "recovery phrase is empty or too long",
        "password_too_short" => "new password is too short",
        "password_too_long" => "new password is too long",
        "unsupported_media_type" => "content-type must be application/json",
        "invalid_credentials" => "wrong username, password or recovery phrase",
        "too_many_attempts" => "too many failed attempts; try again later",
        "unauthenticated" => "sign in first",
        "wrong_password" => "current password is wrong",
        "not_found" => "no such resource",
        "workplace_not_found" => "no such workplace",
        "rate_not_found" => "no rate with this effective date",
        "travel_not_found" => "no travel amount with this effective date",
        "bonus_not_found" => "no such bonus",
        "invalid_month" => "month must be YYYY-MM",
        "invalid_credit_points" => "credit_points_hundredths out of range",
        "unknown_workplace" => "workplace_id does not name an existing workplace",
        "open_shift_exists" => "another shift is already open; stop it first",
        "shift_deleted" => "this shift was deleted",
        "invalid_id" => "id must be a lowercase UUID v4",
        "id_mismatch" => "id in the body differs from the id in the path",
        "invalid_name" => "name must be 1 to 100 characters",
        "invalid_colour" => "colour must be #rrggbb",
        "invalid_week_days" => "week_days must be 5 or 6, and 5 for day_five_day",
        "invalid_date" => "date must be YYYY-MM-DD",
        "invalid_daily_standard" => "daily_standard_minutes must be null or 1 to 1440",
        "invalid_rest_window" => "rest window start and end must be valid weekday times",
        "invalid_amount" => "amount out of range",
        "invalid_pay_rule" => "pay rule out of range",
        "invalid_instant" => "instant must be ISO-8601 with an offset, e.g. 2026-12-16T06:00:00Z",
        "invalid_range" => "end must be after start and the range must be valid",
        "shift_too_long" => "a shift cannot be longer than 48 hours",
        "break_too_long" => "break must be 0 to 1440 minutes and not longer than the shift",
        "invalid_note" => "note must be at most 2000 characters",
        "invalid_query" => "query parameters are missing or invalid",
        "params_not_available" => "no tax parameters are in force for this period",
        "invalid_kind" => "kind must be vacation or sick",
        "day_mark_not_found" => "no such day mark",
        "day_mark_exists" => "this day already has a mark of this kind",
        "database_not_empty" => {
            "import needs an empty database (no workplaces, shifts or other records)"
        }
        "invalid_import" => "import file is not a valid export of this app",
        _ => "internal error",
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code) = match self {
            Self::InvalidInput(code) => (StatusCode::UNPROCESSABLE_ENTITY, code),
            Self::UnsupportedMediaType => {
                (StatusCode::UNSUPPORTED_MEDIA_TYPE, "unsupported_media_type")
            }
            Self::InvalidCredentials => (StatusCode::UNAUTHORIZED, "invalid_credentials"),
            Self::TooManyAttempts { .. } => (StatusCode::TOO_MANY_REQUESTS, "too_many_attempts"),
            Self::Unauthenticated { .. } => (StatusCode::UNAUTHORIZED, "unauthenticated"),
            Self::WrongPassword => (StatusCode::FORBIDDEN, "wrong_password"),
            Self::NotFound(code) => (StatusCode::NOT_FOUND, code),
            Self::OpenShiftExists { .. } => (StatusCode::CONFLICT, "open_shift_exists"),
            Self::ShiftDeleted => (StatusCode::GONE, "shift_deleted"),
            Self::Conflict(code) => (StatusCode::CONFLICT, code),
            Self::Internal => (StatusCode::INTERNAL_SERVER_ERROR, "internal"),
        };
        let open_shift_id = match &self {
            Self::OpenShiftExists { open_shift_id } => Some(open_shift_id.clone()),
            _ => None,
        };
        let body = ErrorBody {
            error: code,
            message: message(code),
            open_shift_id,
        };
        let mut response = (status, Json(body)).into_response();
        match self {
            Self::Unauthenticated { clear_cookie: true } => {
                response
                    .headers_mut()
                    .insert(SET_COOKIE, token::clear_cookie());
            }
            Self::TooManyAttempts { retry_after_secs } => {
                response
                    .headers_mut()
                    .insert(RETRY_AFTER, HeaderValue::from(retry_after_secs.max(1)));
            }
            _ => {}
        }
        response
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(err: sqlx::Error) -> Self {
        tracing::error!(error = %err, "database error");
        Self::Internal
    }
}

impl From<password::HashError> for ApiError {
    fn from(_: password::HashError) -> Self {
        tracing::error!("hashing failed");
        Self::Internal
    }
}

/// JSON body extractor whose rejection never echoes the body (serde messages can quote values,
/// such as a password).
pub struct ApiJson<T>(pub T);

impl<T: DeserializeOwned, S: Send + Sync> FromRequest<S> for ApiJson<T> {
    type Rejection = ApiError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        match Json::<T>::from_request(req, state).await {
            Ok(Json(value)) => Ok(Self(value)),
            Err(JsonRejection::MissingJsonContentType(_)) => Err(ApiError::UnsupportedMediaType),
            Err(_) => Err(ApiError::InvalidInput("invalid_body")),
        }
    }
}

fn check_len(value: &str, max_bytes: usize, code: &'static str) -> Result<(), ApiError> {
    if value.is_empty() || value.len() > max_bytes {
        return Err(ApiError::InvalidInput(code));
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub new_password: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecoverRequest {
    pub username: String,
    pub recovery_phrase: String,
    pub new_password: String,
}

#[derive(Debug, Serialize)]
pub struct Me {
    pub username: String,
}

#[derive(Debug, Serialize)]
pub struct Recovered {
    /// The new recovery phrase, shown once.
    pub new_recovery_phrase: String,
}

fn with_cookie(mut response: Response, cookie: HeaderValue) -> Response {
    response.headers_mut().insert(SET_COOKIE, cookie);
    response
}

fn no_content() -> Response {
    StatusCode::NO_CONTENT.into_response()
}

/// Middleware: refuses the request with 401 unless it carries a valid session cookie.
pub async fn require_session(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let had_cookie = token::has_cookie(req.headers());
    let Some(tok) = token::from_headers(req.headers()) else {
        return Err(ApiError::Unauthenticated {
            clear_cookie: had_cookie,
        });
    };
    let now = state.clock.now();
    match session::authenticate(&state.pool, &tok, now, state.lifetimes).await? {
        Some(s) => {
            req.extensions_mut().insert(s);
            Ok(next.run(req).await)
        }
        None => Err(ApiError::Unauthenticated { clear_cookie: true }),
    }
}

/// Creates a session in `tx` and returns its `Set-Cookie` value and row id.
async fn new_session(
    state: &AppState,
    tx: &mut sqlx::SqliteConnection,
    user_id: i64,
    now: i64,
) -> Result<(HeaderValue, i64), ApiError> {
    let (tok, id) = session::create(tx, user_id, now, state.lifetimes).await?;
    Ok((tok.set_cookie(state.lifetimes.absolute_secs), id))
}

async fn record_failure(state: &AppState, now: i64, action: &str) -> Result<(), ApiError> {
    state.limiter.failure(now);
    audit::record(
        &state.pool,
        audit::Entry {
            at: now,
            entity: "auth",
            entity_id: None,
            action,
            before: None,
            after: None,
        },
    )
    .await?;
    Ok(())
}

fn check_limit(state: &AppState) -> Result<(), ApiError> {
    state
        .limiter
        .check(state.clock.now())
        .map_err(|retry_after_secs| ApiError::TooManyAttempts { retry_after_secs })
}

/// `POST /api/auth/login` → 204 + session cookie.
pub async fn login(
    State(state): State<AppState>,
    ApiJson(body): ApiJson<LoginRequest>,
) -> Result<Response, ApiError> {
    check_len(&body.username, MAX_USERNAME_BYTES, "invalid_username")?;
    check_len(&body.password, MAX_PASSWORD_BYTES, "invalid_password")?;
    let _one_at_a_time = state.auth_gate.lock().await;
    check_limit(&state)?;
    let user = account::find_by_username(&state.pool, &body.username).await?;
    // Unknown username: verify against a dummy hash so timing does not reveal it.
    let phc = user
        .as_ref()
        .map_or_else(|| state.dummy_hash.to_string(), |u| u.password_hash.clone());
    let matched = password::verify_blocking(phc, body.password).await;
    let now = state.clock.now();
    // Only failures against the real username count toward the lock, so a stranger who does not
    // know it cannot lock the owner out (security review M1). Same answer either way.
    let known = user.is_some();
    let Some(user) = user.filter(|_| matched) else {
        if known {
            record_failure(&state, now, "login_failure").await?;
        }
        return Err(ApiError::InvalidCredentials);
    };
    state.limiter.success();
    let mut tx = state.pool.begin().await?;
    session::delete_expired(&mut *tx, now).await?;
    let (cookie, id) = new_session(&state, &mut tx, user.id, now).await?;
    audit::record(
        &mut *tx,
        audit::Entry {
            at: now,
            entity: "session",
            entity_id: Some(id.to_string()),
            action: "login",
            before: None,
            after: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(with_cookie(no_content(), cookie))
}

/// `POST /api/auth/logout` → 204: ends this session.
pub async fn logout(
    State(state): State<AppState>,
    Extension(current): Extension<Session>,
) -> Result<Response, ApiError> {
    let mut tx = state.pool.begin().await?;
    session::delete_one(&mut *tx, current.id).await?;
    audit::record(
        &mut *tx,
        audit::Entry {
            at: state.clock.now(),
            entity: "session",
            entity_id: Some(current.id.to_string()),
            action: "logout",
            before: None,
            after: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(with_cookie(no_content(), token::clear_cookie()))
}

/// `POST /api/auth/logout-all` → 204: ends every session, this one included.
pub async fn logout_all(
    State(state): State<AppState>,
    Extension(current): Extension<Session>,
) -> Result<Response, ApiError> {
    let mut tx = state.pool.begin().await?;
    let n = session::delete_all(&mut *tx, current.user_id, None).await?;
    audit::record(
        &mut *tx,
        audit::Entry {
            at: state.clock.now(),
            entity: "user",
            entity_id: Some(current.user_id.to_string()),
            action: "logout_all",
            before: None,
            after: Some(serde_json::json!({ "sessions_deleted": n })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(with_cookie(no_content(), token::clear_cookie()))
}

/// `GET /api/auth/me` → `{username}`.
pub async fn me(
    State(state): State<AppState>,
    Extension(current): Extension<Session>,
) -> Result<Json<Me>, ApiError> {
    let user = account::find_by_id(&state.pool, current.user_id)
        .await?
        .ok_or(ApiError::Unauthenticated { clear_cookie: true })?;
    Ok(Json(Me {
        username: user.username,
    }))
}

/// `POST /api/auth/change-password` → 204. Needs the current password; signs out every other
/// session (this one keeps going on its existing cookie).
pub async fn change_password(
    State(state): State<AppState>,
    Extension(current): Extension<Session>,
    ApiJson(body): ApiJson<ChangePasswordRequest>,
) -> Result<Response, ApiError> {
    check_len(
        &body.current_password,
        MAX_PASSWORD_BYTES,
        "invalid_password",
    )?;
    password::check_new_password(&body.new_password).map_err(ApiError::InvalidInput)?;
    let _one_at_a_time = state.auth_gate.lock().await;
    check_limit(&state)?;
    let user = account::find_by_id(&state.pool, current.user_id)
        .await?
        .ok_or(ApiError::Unauthenticated { clear_cookie: true })?;
    if !password::verify_blocking(user.password_hash.clone(), body.current_password).await {
        record_failure(&state, state.clock.now(), "change_password_failure").await?;
        return Err(ApiError::WrongPassword);
    }
    let new_hash = password::hash_blocking(body.new_password).await?;
    let now = state.clock.now();
    let mut tx = state.pool.begin().await?;
    sqlx::query(
        "UPDATE user SET password_hash = ?1, password_changed_at = ?2, \
         updated_at = max(?2, created_at) WHERE id = ?3",
    )
    .bind(&new_hash)
    .bind(now)
    .bind(user.id)
    .execute(&mut *tx)
    .await?;
    let n = session::delete_all(&mut *tx, user.id, Some(current.id)).await?;
    audit::record(
        &mut *tx,
        audit::Entry {
            at: now,
            entity: "user",
            entity_id: Some(user.id.to_string()),
            action: "change_password",
            before: None,
            after: Some(serde_json::json!({ "sessions_deleted": n })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(no_content())
}

/// `POST /api/auth/recover` → `{new_recovery_phrase}` + session cookie. Single use: the phrase is
/// replaced in the same transaction as the password, every existing session is signed out, and
/// the caller is signed in with a new session.
pub async fn recover(
    State(state): State<AppState>,
    ApiJson(body): ApiJson<RecoverRequest>,
) -> Result<Response, ApiError> {
    check_len(&body.username, MAX_USERNAME_BYTES, "invalid_username")?;
    check_len(
        &body.recovery_phrase,
        MAX_PHRASE_BYTES,
        "invalid_recovery_phrase",
    )?;
    password::check_new_password(&body.new_password).map_err(ApiError::InvalidInput)?;
    let _one_at_a_time = state.auth_gate.lock().await;
    check_limit(&state)?;
    let user: Option<User> = account::find_by_username(&state.pool, &body.username).await?;
    let canonical = phrase::normalize(&body.recovery_phrase).unwrap_or_default();
    let stored = user.as_ref().and_then(|u| u.recovery_phrase_hash.clone());
    let phc = stored
        .clone()
        .unwrap_or_else(|| state.dummy_hash.to_string());
    let matched = password::verify_blocking(phc, canonical).await;
    let now = state.clock.now();
    let known = user.is_some();
    let (Some(user), Some(old_phrase_hash), true) = (user, stored, matched) else {
        if known {
            record_failure(&state, now, "recover_failure").await?;
        }
        return Err(ApiError::InvalidCredentials);
    };
    state.limiter.success();
    let new_phrase = Phrase::generate().map_err(|_| ApiError::Internal)?;
    let password_hash = password::hash_blocking(body.new_password).await?;
    let phrase_hash = password::hash_blocking(new_phrase.canonical().to_owned()).await?;

    let mut tx = state.pool.begin().await?;
    // Compare-and-swap: only succeeds if the phrase has not been used meanwhile.
    let updated = sqlx::query(
        "UPDATE user SET password_hash = ?1, recovery_phrase_hash = ?2, password_changed_at = ?3, \
         updated_at = max(?3, created_at) WHERE id = ?4 AND recovery_phrase_hash = ?5",
    )
    .bind(&password_hash)
    .bind(&phrase_hash)
    .bind(now)
    .bind(user.id)
    .bind(&old_phrase_hash)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if updated != 1 {
        return Err(ApiError::InvalidCredentials);
    }
    let n = session::delete_all(&mut *tx, user.id, None).await?;
    let (cookie, _) = new_session(&state, &mut tx, user.id, now).await?;
    audit::record(
        &mut *tx,
        audit::Entry {
            at: now,
            entity: "user",
            entity_id: Some(user.id.to_string()),
            action: "recover",
            before: None,
            after: Some(serde_json::json!({ "sessions_deleted": n })),
        },
    )
    .await?;
    tx.commit().await?;
    let body = Recovered {
        new_recovery_phrase: new_phrase.display(),
    };
    Ok(with_cookie(Json(body).into_response(), cookie))
}
