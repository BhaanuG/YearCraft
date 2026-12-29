//! REST API handlers for authentication and core YearCraft modules.
//! Every protected handler resolves the authenticated `user_id` from the HttpOnly session cookie
//! and scopes all database operations strictly to that user.

use crate::auth::{
    build_session_cookie, clear_session_cookie, extract_session_token, generate_session_token,
    hash_password, hash_session_token, verify_password, SESSION_TTL_DAYS,
};
use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{Duration, Utc};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;
use yearcraft_shared::{
    calc::compute_finance_summary,
    validation::{validate_email, validate_password, validate_title},
    CreateTaskRequest, CreateTransactionRequest, LoginRequest, RegisterRequest,
    UpdateGoalProgressRequest, UpsertJournalRequest, UpsertMoodRequest,
};

#[derive(Clone)]
pub struct AppState {
    pub pool: Option<PgPool>,
    pub cookie_secure: bool,
}

fn json_error(status: StatusCode, msg: &str) -> Response {
    (status, Json(json!({ "error": msg }))).into_response()
}

fn require_pool(state: &AppState) -> Result<&PgPool, Response> {
    state.pool.as_ref().ok_or_else(|| {
        json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Database is not configured. Set DATABASE_URL to enable persistence.",
        )
    })
}

async fn require_user(headers: &HeaderMap, pool: &PgPool) -> Result<(Uuid, Uuid), Response> {
    let cookie_header = headers
        .get(header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let raw_token = extract_session_token(cookie_header)
        .ok_or_else(|| json_error(StatusCode::UNAUTHORIZED, "Authentication required."))?;
    let token_hash = hash_session_token(&raw_token);
    yearcraft_db::resolve_session(pool, &token_hash)
        .await
        .map_err(|_| json_error(StatusCode::INTERNAL_SERVER_ERROR, "Session lookup failed."))?
        .ok_or_else(|| json_error(StatusCode::UNAUTHORIZED, "Invalid or expired session."))
}

pub async fn register(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<RegisterRequest>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let email = match validate_email(&req.email) {
        Ok(e) => e,
        Err(err) => return json_error(StatusCode::BAD_REQUEST, &err.to_string()),
    };
    if let Err(err) = validate_password(&req.password) {
        return json_error(StatusCode::BAD_REQUEST, &err.to_string());
    }
    let display_name = req.display_name.unwrap_or_default().trim().to_string();
    let password_hash = match hash_password(&req.password) {
        Ok(h) => h,
        Err(_) => {
            return json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Failed to secure password.",
            )
        }
    };

    let user = match yearcraft_db::create_user_with_preferences(
        pool,
        &email,
        &password_hash,
        &display_name,
    )
    .await
    {
        Ok(u) => u,
        Err(sqlx::Error::Database(db_err)) if db_err.is_unique_violation() => {
            return json_error(
                StatusCode::CONFLICT,
                "An account with that email already exists.",
            );
        }
        Err(_) => {
            return json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not create account.",
            )
        }
    };

    let raw_token = generate_session_token();
    let token_hash = hash_session_token(&raw_token);
    let expires_at = Utc::now() + Duration::days(SESSION_TTL_DAYS);
    let ua = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok());

    if yearcraft_db::create_session(pool, user.id, &token_hash, ua, None, expires_at)
        .await
        .is_err()
    {
        return json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Account created, but session initialization failed.",
        );
    }

    let cookie = build_session_cookie(&raw_token, state.cookie_secure, SESSION_TTL_DAYS * 86_400);
    (
        StatusCode::CREATED,
        [(header::SET_COOKIE, cookie)],
        Json(json!({ "user": user })),
    )
        .into_response()
}

pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<LoginRequest>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let email = match validate_email(&req.email) {
        Ok(e) => e,
        Err(_) => return json_error(StatusCode::UNAUTHORIZED, "Invalid email or password."),
    };

    let creds = match yearcraft_db::find_user_credentials_by_email(pool, &email).await {
        Ok(Some(c)) => c,
        _ => return json_error(StatusCode::UNAUTHORIZED, "Invalid email or password."),
    };

    if !verify_password(&req.password, &creds.1) {
        return json_error(StatusCode::UNAUTHORIZED, "Invalid email or password.");
    }

    let raw_token = generate_session_token();
    let token_hash = hash_session_token(&raw_token);
    let expires_at = Utc::now() + Duration::days(SESSION_TTL_DAYS);
    let ua = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok());

    if yearcraft_db::create_session(pool, creds.0, &token_hash, ua, None, expires_at)
        .await
        .is_err()
    {
        return json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not create session.",
        );
    }

    let cookie = build_session_cookie(&raw_token, state.cookie_secure, SESSION_TTL_DAYS * 86_400);
    (
        StatusCode::OK,
        [(header::SET_COOKIE, cookie)],
        Json(json!({ "user_id": creds.0 })),
    )
        .into_response()
}

pub async fn logout(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Some(pool) = &state.pool {
        if let Some(cookie_header) = headers.get(header::COOKIE).and_then(|v| v.to_str().ok()) {
            if let Some(raw_token) = extract_session_token(cookie_header) {
                let hash = hash_session_token(&raw_token);
                let _ = yearcraft_db::revoke_session_by_hash(pool, &hash).await;
            }
        }
    }
    let cookie = clear_session_cookie(state.cookie_secure);
    (
        StatusCode::OK,
        [(header::SET_COOKIE, cookie)],
        Json(json!({ "ok": true })),
    )
        .into_response()
}

pub async fn me(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::get_preferences(pool, user_id).await {
        Ok(Some(prefs)) => (
            StatusCode::OK,
            Json(json!({ "user_id": user_id, "preferences": prefs })),
        )
            .into_response(),
        Ok(None) => json_error(StatusCode::NOT_FOUND, "Preferences not found."),
        Err(_) => json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to load profile."),
    }
}

pub async fn list_tasks(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::list_tasks(pool, user_id, None).await {
        Ok(tasks) => (StatusCode::OK, Json(tasks)).into_response(),
        Err(_) => json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to load tasks."),
    }
}

pub async fn create_task(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateTaskRequest>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let title = match validate_title(&req.title, 280) {
        Ok(t) => t,
        Err(e) => return json_error(StatusCode::BAD_REQUEST, &e.to_string()),
    };
    match yearcraft_db::create_task(
        pool,
        user_id,
        &title,
        req.notes.as_deref(),
        req.priority.unwrap_or(1),
        req.due_date,
    )
    .await
    {
        Ok(task) => (StatusCode::CREATED, Json(task)).into_response(),
        Err(_) => json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to create task."),
    }
}

pub async fn delete_task(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(task_id): Path<Uuid>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::delete_task(pool, user_id, task_id).await {
        Ok(true) => StatusCode::NO_CONTENT.into_response(),
        Ok(false) => json_error(StatusCode::NOT_FOUND, "Task not found."),
        Err(_) => json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to delete task."),
    }
}

pub async fn upsert_mood(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<UpsertMoodRequest>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::upsert_mood(pool, user_id, req.logged_on, req.mood, req.note.as_deref())
        .await
    {
        Ok(m) => (StatusCode::OK, Json(m)).into_response(),
        Err(_) => json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to save mood."),
    }
}

pub async fn upsert_journal(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<UpsertJournalRequest>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::upsert_journal(pool, user_id, req.entry_date, &req.title, &req.content)
        .await
    {
        Ok(entry) => (StatusCode::OK, Json(entry)).into_response(),
        Err(_) => json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to save journal."),
    }
}

pub async fn list_goals(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::list_goals(pool, user_id).await {
        Ok(goals) => (StatusCode::OK, Json(goals)).into_response(),
        Err(_) => json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to load goals."),
    }
}

pub async fn update_goal_progress(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(goal_id): Path<Uuid>,
    Json(req): Json<UpdateGoalProgressRequest>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::update_goal_progress(pool, user_id, goal_id, req.progress).await {
        Ok(true) => (StatusCode::OK, Json(json!({ "ok": true }))).into_response(),
        Ok(false) => json_error(StatusCode::NOT_FOUND, "Goal not found."),
        Err(_) => json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to update goal."),
    }
}

pub async fn finance_summary(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::list_transactions(pool, user_id).await {
        Ok(txs) => (StatusCode::OK, Json(compute_finance_summary(&txs))).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to load finance summary.",
        ),
    }
}

pub async fn create_transaction(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateTransactionRequest>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    if req.amount <= rust_decimal::Decimal::ZERO {
        return json_error(StatusCode::BAD_REQUEST, "Amount must be greater than zero.");
    }
    let category = match validate_title(&req.category, 80) {
        Ok(c) => c,
        Err(e) => return json_error(StatusCode::BAD_REQUEST, &e.to_string()),
    };
    match yearcraft_db::create_transaction(
        pool,
        user_id,
        req.amount,
        &category,
        req.is_income,
        req.description.as_deref(),
        req.occurred_on,
    )
    .await
    {
        Ok(tx) => (StatusCode::CREATED, Json(tx)).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to create transaction.",
        ),
    }
}
