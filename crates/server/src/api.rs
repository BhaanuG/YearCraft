//! REST API handlers for authentication and core YearCraft modules.
//! Every protected handler resolves the authenticated `user_id` from the HttpOnly session cookie
//! and scopes all database operations strictly to that user.

use crate::auth::{
    build_session_cookie, clear_session_cookie, extract_session_token, generate_session_token,
    hash_password, hash_session_token, verify_password, SESSION_TTL_DAYS,
};
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{Duration, NaiveDate, Utc};
use serde::Deserialize;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;
use yearcraft_shared::{
    calc::compute_finance_summary,
    validation::{
        validate_email, validate_hex_color, validate_image_url, validate_month_year,
        validate_password, validate_title,
    },
    CreateCalendarEventRequest, CreateGoalRequest, CreateHabitRequest, CreateTaskRequest,
    CreateTransactionRequest, CreateWorkoutRequest, LoginRequest, RegisterRequest,
    ToggleHabitRequest, UpdateGoalProgressRequest, UpsertHealthLogRequest, UpsertJournalRequest,
    UpsertMoodRequest, WORKOUT_TYPES,
};

#[derive(Clone)]
pub struct AppState {
    pub pool: Option<PgPool>,
    pub cookie_secure: bool,
    pub weather_cache: crate::weather::WeatherCache,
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
    if !crate::security::registration_enabled() {
        return json_error(
            StatusCode::FORBIDDEN,
            "Registration is closed on this private instance.",
        );
    }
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

    let user = match yearcraft_db::create_account(
        pool,
        &email,
        &password_hash,
        (!crate::security::auth_only_mode()).then_some(display_name.as_str()),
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
    if crate::security::auth_only_mode() {
        return Json(json!({"user_id":user_id})).into_response();
    }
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
    if let Some(rule) = req.recurrence.as_deref() {
        if req.due_date.is_none() || !matches!(rule, "daily" | "weekly" | "month_end") {
            return json_error(
                StatusCode::BAD_REQUEST,
                "Choose a repeat interval and first due date.",
            );
        }
    }
    match yearcraft_db::create_task(
        pool,
        req.recurrence.as_deref(),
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
    if req.title.chars().count() > 200 || req.content.chars().count() > 50000 {
        return json_error(
            StatusCode::BAD_REQUEST,
            "Limit the title to 200 and journal text to 50,000 characters.",
        );
    }
    match yearcraft_db::upsert_journal(
        pool,
        user_id,
        req.entry_date,
        &req.title,
        &req.content,
        req.previous,
    )
    .await
    {
        Ok(entry) => (StatusCode::OK, Json(entry)).into_response(),
        Err(sqlx::Error::RowNotFound) => json_error(
            StatusCode::CONFLICT,
            "A different version is saved. Copy your draft before reloading.",
        ),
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
    if req.amount <= rust_decimal::Decimal::ZERO
        || req.amount.normalize().scale() > 2
        || req.amount >= rust_decimal::Decimal::from(1_000_000_000_000_i64)
    {
        return json_error(
            StatusCode::BAD_REQUEST,
            "Enter a positive amount under one trillion with up to two decimal places.",
        );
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

#[derive(Deserialize)]
pub struct ToggleTaskBody {
    pub completed: bool,
}

pub async fn update_task(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(task_id): Path<Uuid>,
    Json(req): Json<ToggleTaskBody>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::update_task_completed(pool, user_id, task_id, req.completed).await {
        Ok(Some(task)) => (StatusCode::OK, Json(task)).into_response(),
        Ok(None) => json_error(StatusCode::NOT_FOUND, "Task not found."),
        Err(_) => json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to update task."),
    }
}

#[derive(Deserialize)]
pub struct DateQuery {
    pub date: Option<NaiveDate>,
}

#[derive(Deserialize)]
pub struct YearQuery {
    pub year: Option<i32>,
}

pub async fn list_habits(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<DateQuery>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let today = q.date.unwrap_or_else(|| Utc::now().date_naive());
    match yearcraft_db::list_habits(pool, user_id, today).await {
        Ok(list) => (StatusCode::OK, Json(list)).into_response(),
        Err(_) => json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to load habits."),
    }
}

pub async fn create_habit(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateHabitRequest>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let name = match validate_title(&req.name, 120) {
        Ok(n) => n,
        Err(e) => return json_error(StatusCode::BAD_REQUEST, &e.to_string()),
    };
    let icon = req.icon.unwrap_or_else(|| "spark".into());
    let color = req
        .color
        .and_then(|c| validate_hex_color(&c).ok())
        .unwrap_or_else(|| "#6366f1".into());
    let target = req.target_per_week.unwrap_or(7).clamp(1, 7);
    match yearcraft_db::create_habit(pool, user_id, &name, &icon, &color, target).await {
        Ok(id) => (StatusCode::CREATED, Json(json!({ "id": id, "name": name }))).into_response(),
        Err(_) => json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to create habit."),
    }
}

pub async fn toggle_habit(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(habit_id): Path<Uuid>,
    Json(req): Json<ToggleHabitRequest>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    if req.skipped && req.completed {
        return json_error(StatusCode::BAD_REQUEST, "Choose completed or skipped.");
    }
    if let Some(value) = req.quantity {
        if req.skipped || req.completed || !(0..=1_000_000).contains(&value) {
            return json_error(
                StatusCode::BAD_REQUEST,
                "Enter a daily total from 0 to 1000000.",
            );
        }
        return match sqlx::query("INSERT INTO habit_logs(user_id,habit_id,logged_on,completed,skipped,quantity,quantity_target,unit)
 SELECT $1,$2,$3,$4>=h.quantity_target,false,$4,h.quantity_target,h.unit FROM habits h
 WHERE h.user_id=$1 AND h.id=$2 AND h.active AND h.quantity_target=$5 AND h.unit=$6 FOR SHARE
 ON CONFLICT(habit_id,logged_on) DO UPDATE SET quantity=EXCLUDED.quantity,quantity_target=EXCLUDED.quantity_target,unit=EXCLUDED.unit,completed=EXCLUDED.completed,skipped=false
 WHERE habit_logs.user_id=$1 AND (habit_logs.quantity IS NULL OR habit_logs.unit=EXCLUDED.unit AND habit_logs.quantity_target=EXCLUDED.quantity_target)")
 .bind(user_id).bind(habit_id).bind(req.logged_on).bind(value).bind(req.expected_target).bind(req.expected_unit).execute(pool).await{
 Ok(r) if r.rows_affected()==1=>Json(json!({"ok":true})).into_response(),
 Ok(_)=>json_error(StatusCode::CONFLICT,"Quantity target changed or unavailable. Reload before logging."),
 Err(_)=>json_error(StatusCode::SERVICE_UNAVAILABLE,"Could not record this total.")
 };
    }
    match yearcraft_db::toggle_habit_log(
        pool,
        user_id,
        habit_id,
        req.logged_on,
        req.completed,
        req.skipped,
    )
    .await
    {
        Ok(true) => (StatusCode::OK, Json(json!({ "ok": true }))).into_response(),
        Ok(false) => json_error(StatusCode::NOT_FOUND, "Habit not found."),
        Err(_) => json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to toggle habit."),
    }
}

pub async fn delete_habit(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(habit_id): Path<Uuid>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::delete_habit(pool, user_id, habit_id).await {
        Ok(true) => StatusCode::NO_CONTENT.into_response(),
        Ok(false) => json_error(StatusCode::NOT_FOUND, "Habit not found."),
        Err(_) => json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to delete habit."),
    }
}

pub async fn list_moods(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<YearQuery>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let year = q
        .year
        .unwrap_or_else(|| chrono::Datelike::year(&Utc::now()))
        .clamp(2000, 2100);
    match yearcraft_db::list_moods_for_year(pool, user_id, year).await {
        Ok(moods) => (StatusCode::OK, Json(moods)).into_response(),
        Err(_) => json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to load moods."),
    }
}

pub async fn get_journal(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<DateQuery>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let date = q.date.unwrap_or_else(|| Utc::now().date_naive());
    match yearcraft_db::get_journal_by_date(pool, user_id, date).await {
        Ok(entry) => (StatusCode::OK, Json(entry)).into_response(),
        Err(_) => json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to load journal."),
    }
}

pub async fn list_calendar_events(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::list_calendar_events(pool, user_id).await {
        Ok(list) => (StatusCode::OK, Json(list)).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to load calendar events.",
        ),
    }
}

pub async fn create_calendar_event(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateCalendarEventRequest>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let title = match validate_title(&req.title, 200) {
        Ok(t) => t,
        Err(e) => return json_error(StatusCode::BAD_REQUEST, &e.to_string()),
    };
    let cat = req.category.unwrap_or_else(|| "general".into());
    let weeks = req.weeks.unwrap_or(1);
    let times = req.start_time.map(|start| (start, req.end_time));
    let reminder = cat == "reminder";
    if !(1..=52).contains(&weeks)
        || cat.trim().is_empty()
        || cat.chars().count() > 80
        || (reminder && (weeks != 1 || req.end_time.is_some()))
        || (!reminder && req.start_time.is_some() != req.end_time.is_some())
        || times.is_some_and(|(a, b)| Some(a) == b)
        || req.all_day.is_some_and(|flag| flag != times.is_none())
    {
        return json_error(
            StatusCode::BAD_REQUEST,
            "Events need both times or neither and 1–52 occurrences. Reminders take one optional start time.",
        );
    }
    match yearcraft_db::create_calendar_event(
        pool,
        user_id,
        &title,
        req.event_date,
        &cat,
        times,
        weeks,
    )
    .await
    {
        Ok(ev) => (StatusCode::CREATED, Json(ev)).into_response(),
        Err(_) => json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to create event."),
    }
}

pub async fn delete_calendar_event(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(event_id): Path<Uuid>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::delete_calendar_event(pool, user_id, event_id).await {
        Ok(true) => StatusCode::NO_CONTENT.into_response(),
        Ok(false) => json_error(StatusCode::NOT_FOUND, "Event not found."),
        Err(_) => json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to delete event."),
    }
}

pub async fn get_health_log(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<DateQuery>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let date = q.date.unwrap_or_else(|| Utc::now().date_naive());
    match yearcraft_db::get_health_log(pool, user_id, date).await {
        Ok(log) => (StatusCode::OK, Json(log)).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to load health log.",
        ),
    }
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EraseWellness {
    owner: uuid::Uuid,
    start: NaiveDate,
    end: NaiveDate,
    category: String,
    confirmed: bool,
}

pub async fn erase_wellness(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<EraseWellness>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    if id != req.owner || !req.confirmed || req.start > req.end {
        return json_error(
            StatusCode::BAD_REQUEST,
            "Check the account, dates and confirmation.",
        );
    }
    let sql=match req.category.as_str(){
        "Daily health" => "DELETE FROM health_logs WHERE user_id=$1 AND logged_on BETWEEN $2 AND $3",
        "Sleep" => "UPDATE health_logs SET sleep_hours=NULL,sleep_quality=NULL,updated_at=now() WHERE user_id=$1 AND logged_on BETWEEN $2 AND $3 AND (sleep_hours IS NOT NULL OR sleep_quality IS NOT NULL)",
        "Mood" => "DELETE FROM daily_moods WHERE user_id=$1 AND logged_on BETWEEN $2 AND $3",
        "Workouts" => "DELETE FROM workouts WHERE user_id=$1 AND logged_on BETWEEN $2 AND $3",
        "Meals" => "DELETE FROM meals WHERE user_id=$1 AND logged_on BETWEEN $2 AND $3",
        "Reminder history" => "DELETE FROM wellness_reminder_events w USING user_preferences p LEFT JOIN user_environment_prefs e ON e.user_id=p.user_id WHERE w.user_id=$1 AND p.user_id=$1 AND (w.created_at AT TIME ZONE coalesce(e.timezone,p.timezone,'UTC'))::date BETWEEN $2 AND $3",
        _=>return json_error(StatusCode::BAD_REQUEST,"Choose a wellness category.")
    };
    let result:Result<u64,sqlx::Error>=async{
        let mut tx=pool.begin().await?;
        let count=sqlx::query(sql).bind(id).bind(req.start).bind(req.end).execute(&mut *tx).await?.rows_affected();
        if count>0 && matches!(req.category.as_str(),"Sleep"|"Daily health"){
            // Source triggers fence workers and clear the snapshot. Notices cascade from insights.
            sqlx::query("DELETE FROM insights WHERE user_id=$1 AND category='wellness'").bind(id).execute(&mut *tx).await?;
            sqlx::query("DELETE FROM recommendation_feedback WHERE user_id=$1 AND rec_key LIKE 'wellness:%'").bind(id).execute(&mut *tx).await?;
            sqlx::query("UPDATE period_reviews SET details=details-'Average sleep hours' WHERE user_id=$1 AND starts_on<=$3 AND ends_before>$2").bind(id).bind(req.start).bind(req.end).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        Ok(count)
    }.await;
    match result {
        Ok(n) => Json(n).into_response(),
        Err(_) => json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Could not confirm deletion. Check your history before retrying.",
        ),
    }
}

pub async fn upsert_health_log(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<UpsertHealthLogRequest>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::upsert_health_log_full(
        pool,
        user_id,
        req.logged_on,
        req.water_glasses,
        req.sleep_hours,
        req.sleep_quality,
        req.steps,
    )
    .await
    {
        Ok(log) => (StatusCode::OK, Json(log)).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to save health log.",
        ),
    }
}

pub async fn list_workouts(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::list_workouts(pool, user_id).await {
        Ok(list) => (StatusCode::OK, Json(list)).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to load workouts.",
        ),
    }
}

pub async fn create_workout(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateWorkoutRequest>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let wt = if WORKOUT_TYPES.contains(&req.workout_type.as_str()) {
        req.workout_type.as_str()
    } else {
        "Other"
    };
    match yearcraft_db::create_workout(
        pool,
        user_id,
        req.logged_on,
        wt,
        req.duration_minutes,
        req.calories,
        req.notes.as_deref(),
    )
    .await
    {
        Ok(w) => (StatusCode::CREATED, Json(w)).into_response(),
        Err(_) => json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to log workout."),
    }
}

pub async fn delete_workout(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(workout_id): Path<Uuid>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::delete_workout(pool, user_id, workout_id).await {
        Ok(true) => StatusCode::NO_CONTENT.into_response(),
        Ok(false) => json_error(StatusCode::NOT_FOUND, "Workout not found."),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to delete workout.",
        ),
    }
}

#[derive(Deserialize)]
pub struct CreateMealBody {
    pub logged_on: NaiveDate,
    pub meal_type: String,
    pub description: String,
}

#[derive(Deserialize)]
pub struct ToggleMealBody {
    pub checked: bool,
}

pub async fn list_meals(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::list_meals(pool, user_id).await {
        Ok(list) => (StatusCode::OK, Json(list)).into_response(),
        Err(_) => json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to load meals."),
    }
}

pub async fn create_meal(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateMealBody>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let desc = match validate_title(&req.description, 240) {
        Ok(d) => d,
        Err(e) => return json_error(StatusCode::BAD_REQUEST, &e.to_string()),
    };
    match yearcraft_db::create_meal(pool, user_id, req.logged_on, &req.meal_type, &desc).await {
        Ok(m) => (StatusCode::CREATED, Json(m)).into_response(),
        Err(_) => json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to add meal."),
    }
}

pub async fn toggle_meal(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(meal_id): Path<Uuid>,
    Json(req): Json<ToggleMealBody>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::toggle_meal(pool, user_id, meal_id, req.checked).await {
        Ok(true) => (StatusCode::OK, Json(json!({ "ok": true }))).into_response(),
        Ok(false) => json_error(StatusCode::NOT_FOUND, "Meal not found."),
        Err(_) => json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to update meal."),
    }
}

pub async fn delete_meal(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(meal_id): Path<Uuid>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::delete_meal(pool, user_id, meal_id).await {
        Ok(true) => StatusCode::NO_CONTENT.into_response(),
        Ok(false) => json_error(StatusCode::NOT_FOUND, "Meal not found."),
        Err(_) => json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to delete meal."),
    }
}

pub async fn create_goal(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateGoalRequest>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let title = match validate_title(&req.title, 200) {
        Ok(t) => t,
        Err(e) => return json_error(StatusCode::BAD_REQUEST, &e.to_string()),
    };
    let cat = req.category.unwrap_or_else(|| "personal".into());
    let is_primary = req.is_primary.unwrap_or(false);
    if req.target_date.is_some_and(|d| {
        d < NaiveDate::from_ymd_opt(1, 1, 1).unwrap()
            || d > NaiveDate::from_ymd_opt(9999, 12, 31).unwrap()
    }) {
        return json_error(StatusCode::BAD_REQUEST, "Invalid goal date.");
    }
    match yearcraft_db::create_goal(pool, user_id, &title, &cat, is_primary,req.target_date).await {
        Ok(id) => (
            StatusCode::CREATED,
            Json(json!({ "id": id, "title": title, "category": cat,"target_date":req.target_date, "progress": 0 })),
        )
            .into_response(),
        Err(_) => json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to create goal."),
    }
}

pub async fn delete_goal(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(goal_id): Path<Uuid>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::delete_goal(pool, user_id, goal_id).await {
        Ok(true) => StatusCode::NO_CONTENT.into_response(),
        Ok(false) => json_error(StatusCode::NOT_FOUND, "Goal not found."),
        Err(_) => json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to delete goal."),
    }
}

pub async fn list_transactions(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::list_transactions(pool, user_id).await {
        Ok(txs) => (StatusCode::OK, Json(txs)).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to load transactions.",
        ),
    }
}

pub async fn delete_transaction(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(tx_id): Path<Uuid>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::delete_transaction(pool, user_id, tx_id).await {
        Ok(true) => StatusCode::NO_CONTENT.into_response(),
        Ok(false) => json_error(StatusCode::NOT_FOUND, "Transaction not found."),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to delete transaction.",
        ),
    }
}

#[derive(Deserialize)]
pub struct UpsertSavingsTargetBody {
    pub current_amount: Option<rust_decimal::Decimal>,
    pub target_date: Option<NaiveDate>,
    #[serde(default)]
    pub clear_deadline: bool,
    pub title: Option<String>,
    pub target_amount: rust_decimal::Decimal,
}

pub async fn list_savings_goals(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::list_savings_goals(pool, user_id).await {
        Ok(list) => (StatusCode::OK, Json(list)).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to load savings goals.",
        ),
    }
}

pub async fn upsert_savings_goal(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<UpsertSavingsTargetBody>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let valid = |v: rust_decimal::Decimal| {
        v >= rust_decimal::Decimal::ZERO
            && v < rust_decimal::Decimal::from(1_000_000_000_000i64)
            && v.round_dp(2) == v
    };
    if !valid(req.target_amount)
        || req.current_amount.is_some_and(|v| !valid(v))
        || req.clear_deadline && req.target_date.is_some()
    {
        return json_error(
            StatusCode::BAD_REQUEST,
            "Check the savings amounts and deadline.",
        );
    }
    if req.target_amount <= rust_decimal::Decimal::ZERO {
        return json_error(
            StatusCode::BAD_REQUEST,
            "Target amount must be greater than zero.",
        );
    }
    let title = req
        .title
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| "2027 Savings Goal".into());
    let Ok(title) = validate_title(&title, 160) else {
        return json_error(StatusCode::BAD_REQUEST, "Invalid goal title.");
    };
    match yearcraft_db::upsert_primary_savings_goal(
        pool,
        user_id,
        &title,
        req.target_amount,
        req.current_amount,
        req.target_date,
        req.clear_deadline,
    )
    .await
    {
        Ok(g) => (StatusCode::OK, Json(g)).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to save savings goal.",
        ),
    }
}

#[derive(Deserialize)]
pub struct CreateContentBody {
    pub title: String,
    pub platform: String,
    pub status: Option<String>,
}

#[derive(Deserialize)]
pub struct UpdateContentStatusBody {
    pub status: String,
}

pub async fn list_content_items(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::list_content_items(pool, user_id).await {
        Ok(list) => (StatusCode::OK, Json(list)).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to load content items.",
        ),
    }
}

pub async fn create_content_item(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateContentBody>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let title = match validate_title(&req.title, 200) {
        Ok(t) => t,
        Err(e) => return json_error(StatusCode::BAD_REQUEST, &e.to_string()),
    };
    let status = req.status.unwrap_or_else(|| "idea".into()).to_lowercase();
    match yearcraft_db::create_content_item(pool, user_id, &title, &req.platform, &status).await {
        Ok(item) => (StatusCode::CREATED, Json(item)).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to create content item.",
        ),
    }
}

pub async fn update_content_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(item_id): Path<Uuid>,
    Json(req): Json<UpdateContentStatusBody>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::update_content_status(pool, user_id, item_id, &req.status).await {
        Ok(true) => (StatusCode::OK, Json(json!({ "ok": true }))).into_response(),
        Ok(false) => json_error(StatusCode::NOT_FOUND, "Content item not found."),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to update content item.",
        ),
    }
}

pub async fn delete_content_item(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(item_id): Path<Uuid>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::delete_content_item(pool, user_id, item_id).await {
        Ok(true) => StatusCode::NO_CONTENT.into_response(),
        Ok(false) => json_error(StatusCode::NOT_FOUND, "Content item not found."),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to delete content item.",
        ),
    }
}

#[derive(Deserialize)]
pub struct CreateVisionBody {
    pub title: String,
    pub note: String,
    pub image_url: Option<String>,
}

pub async fn list_vision_items(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::list_vision_items(pool, user_id).await {
        Ok(list) => (StatusCode::OK, Json(list)).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to load vision board.",
        ),
    }
}

pub async fn create_vision_item(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateVisionBody>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let title = match validate_title(&req.title, 160) {
        Ok(t) => t,
        Err(e) => return json_error(StatusCode::BAD_REQUEST, &e.to_string()),
    };
    let img = match req
        .image_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => match validate_image_url(raw) {
            Ok(v) => Some(v),
            Err(e) => return json_error(StatusCode::BAD_REQUEST, &e.to_string()),
        },
        None => None,
    };
    match yearcraft_db::create_vision_item_with_image(
        pool,
        user_id,
        &title,
        req.note.trim(),
        img.as_deref(),
    )
    .await
    {
        Ok(item) => (StatusCode::CREATED, Json(item)).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to create vision card.",
        ),
    }
}

pub async fn delete_vision_item(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(item_id): Path<Uuid>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::delete_vision_item(pool, user_id, item_id).await {
        Ok(true) => StatusCode::NO_CONTENT.into_response(),
        Ok(false) => json_error(StatusCode::NOT_FOUND, "Vision card not found."),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to delete vision card.",
        ),
    }
}

#[derive(Deserialize)]
pub struct UpsertMonthlyResetBody {
    pub month_year: String,
    pub achievements: String,
    pub challenges: String,
    pub lessons: String,
    pub next_priorities: String,
}

pub async fn list_monthly_resets(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::list_monthly_resets(pool, user_id).await {
        Ok(list) => (StatusCode::OK, Json(list)).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to load monthly resets.",
        ),
    }
}

pub async fn upsert_monthly_reset(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<UpsertMonthlyResetBody>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let my = match validate_month_year(&req.month_year) {
        Ok(m) => m,
        Err(e) => return json_error(StatusCode::BAD_REQUEST, &e.to_string()),
    };
    match yearcraft_db::upsert_monthly_reset_full(
        pool,
        user_id,
        &my,
        req.achievements.trim(),
        req.challenges.trim(),
        req.lessons.trim(),
        req.next_priorities.trim(),
    )
    .await
    {
        Ok(entry) => (StatusCode::OK, Json(entry)).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to save monthly reset.",
        ),
    }
}

#[derive(Deserialize)]
pub struct UpdatePreferencesBody {
    pub display_name: String,
    pub year_word: String,
    pub primary_color: String,
    pub secondary_color: String,
    pub theme_mode: String,
    pub scene_preference: Option<String>,
    pub reduced_motion: bool,
    pub onboarding_completed: Option<bool>,
}

pub async fn update_preferences(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<UpdatePreferencesBody>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let c1 = match validate_hex_color(&req.primary_color) {
        Ok(c) => c,
        Err(e) => return json_error(StatusCode::BAD_REQUEST, &e.to_string()),
    };
    let c2 = match validate_hex_color(&req.secondary_color) {
        Ok(c) => c,
        Err(e) => return json_error(StatusCode::BAD_REQUEST, &e.to_string()),
    };
    let theme = match req.theme_mode.as_str() {
        "light" | "dark" | "system" => req.theme_mode.as_str(),
        _ => "light",
    };
    let scene = match req.scene_preference.as_deref().unwrap_or("auto") {
        s @ ("auto" | "dawn" | "morning" | "afternoon" | "sunset" | "night") => s,
        _ => "auto",
    };
    let year_word = if req.year_word.trim().is_empty() {
        "Bloom".to_string()
    } else {
        req.year_word.trim().chars().take(32).collect()
    };
    match yearcraft_db::update_preferences(
        pool,
        user_id,
        req.display_name.trim(),
        &year_word,
        &c1,
        &c2,
        theme,
        scene,
        req.reduced_motion,
        req.onboarding_completed.unwrap_or(true),
    )
    .await
    {
        Ok(prefs) => (StatusCode::OK, Json(prefs)).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to save preferences.",
        ),
    }
}

pub async fn list_sessions(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::list_user_sessions(pool, user_id, Some(sid)).await {
        Ok(list) => (StatusCode::OK, Json(list)).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to load sessions.",
        ),
    }
}

pub async fn revoke_session(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(session_id): Path<Uuid>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::revoke_user_session(pool, user_id, session_id).await {
        Ok(true) => StatusCode::NO_CONTENT.into_response(),
        Ok(false) => json_error(StatusCode::NOT_FOUND, "Session not found."),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to revoke session.",
        ),
    }
}

/// OAuth provider initiation endpoint (`/api/auth/oauth/:provider`).
/// Supports `google` (Gmail), `github`, and `apple` once provider credentials are configured in `.env`.
/// Never fabricates authentication when credentials are missing.
pub async fn oauth_start(Path(provider): Path<String>) -> Response {
    let provider_key = provider.trim().to_ascii_lowercase();
    match provider_key.as_str() {
        "google" => {
            if let Ok(client_id) = std::env::var("GOOGLE_CLIENT_ID") {
                if !client_id.trim().is_empty() {
                    let redirect = std::env::var("GOOGLE_REDIRECT_URI")
                        .unwrap_or_else(|_| "http://127.0.0.1:3000/api/auth/oauth/google/callback".into());
                    let url = format!(
                        "https://accounts.google.com/o/oauth2/v2/auth?client_id={}&redirect_uri={}&response_type=code&scope=openid%20email%20profile&access_type=offline&prompt=select_account",
                        client_id.trim(),
                        redirect
                    );
                    return (
                        StatusCode::FOUND,
                        [(header::LOCATION, url)],
                    )
                        .into_response();
                }
            }
            json_error(
                StatusCode::NOT_IMPLEMENTED,
                "Google sign-in is ready to connect: add GOOGLE_CLIENT_ID and GOOGLE_CLIENT_SECRET to .env, or continue with your Gmail address and password below.",
            )
        }
        "github" => {
            if let Ok(client_id) = std::env::var("GITHUB_CLIENT_ID") {
                if !client_id.trim().is_empty() {
                    let redirect = std::env::var("GITHUB_REDIRECT_URI")
                        .unwrap_or_else(|_| "http://127.0.0.1:3000/api/auth/oauth/github/callback".into());
                    let url = format!(
                        "https://github.com/login/oauth/authorize?client_id={}&redirect_uri={}&scope=read:user%20user:email",
                        client_id.trim(),
                        redirect
                    );
                    return (
                        StatusCode::FOUND,
                        [(header::LOCATION, url)],
                    )
                        .into_response();
                }
            }
            json_error(
                StatusCode::NOT_IMPLEMENTED,
                "GitHub sign-in requires GITHUB_CLIENT_ID and GITHUB_CLIENT_SECRET in .env. Use email & password for immediate access.",
            )
        }
        "apple" => json_error(
            StatusCode::NOT_IMPLEMENTED,
            "Apple sign-in requires APPLE_CLIENT_ID and APPLE_TEAM_ID in .env. Use email & password for immediate access.",
        ),
        _ => json_error(StatusCode::NOT_FOUND, "Unsupported authentication provider."),
    }
}

/// Real authenticated dashboard snapshot (`GET /api/dashboard`).
pub async fn dashboard(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<DateQuery>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let today = q.date.unwrap_or_else(|| Utc::now().date_naive());
    match yearcraft_db::get_dashboard_snapshot(pool, user_id, today).await {
        Ok(snap) => (StatusCode::OK, Json(snap)).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to load dashboard.",
        ),
    }
}

#[derive(Deserialize)]
pub struct WaterOnlyBody {
    pub logged_on: NaiveDate,
    pub water_glasses: i16,
}

/// Update ONLY water glasses so Today never overwrites sleep/steps recorded in Health.
pub async fn upsert_water(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<WaterOnlyBody>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::upsert_water_only(pool, user_id, req.logged_on, req.water_glasses).await {
        Ok(log) => (StatusCode::OK, Json(log)).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to save hydration.",
        ),
    }
}

#[derive(Deserialize)]
pub struct CreateMilestoneBody {
    pub title: String,
}

#[derive(Deserialize)]
pub struct ToggleMilestoneBody {
    pub completed: bool,
}

pub async fn create_milestone(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(goal_id): Path<Uuid>,
    Json(req): Json<CreateMilestoneBody>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let title = match validate_title(&req.title, 200) {
        Ok(t) => t,
        Err(e) => return json_error(StatusCode::BAD_REQUEST, &e.to_string()),
    };
    match yearcraft_db::create_goal_milestone(pool, user_id, goal_id, &title).await {
        Ok(Some(m)) => (StatusCode::CREATED, Json(m)).into_response(),
        Ok(None) => json_error(StatusCode::NOT_FOUND, "Goal not found."),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to create milestone.",
        ),
    }
}

pub async fn toggle_milestone(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(milestone_id): Path<Uuid>,
    Json(req): Json<ToggleMilestoneBody>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::toggle_goal_milestone(pool, user_id, milestone_id, req.completed).await {
        Ok(true) => (StatusCode::OK, Json(json!({ "ok": true }))).into_response(),
        Ok(false) => json_error(StatusCode::NOT_FOUND, "Milestone not found."),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to update milestone.",
        ),
    }
}

pub async fn delete_milestone(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(milestone_id): Path<Uuid>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::delete_goal_milestone(pool, user_id, milestone_id).await {
        Ok(true) => StatusCode::NO_CONTENT.into_response(),
        Ok(false) => json_error(StatusCode::NOT_FOUND, "Milestone not found."),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to delete milestone.",
        ),
    }
}

#[derive(Deserialize)]
pub struct MonthYearQuery {
    pub month_year: String,
}

/// Real monthly activity summary for Monthly Reset (`GET /api/monthly-resets/summary?month_year=YYYY-MM`).
pub async fn monthly_summary(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<MonthYearQuery>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let my = match validate_month_year(&q.month_year) {
        Ok(m) => m,
        Err(e) => return json_error(StatusCode::BAD_REQUEST, &e.to_string()),
    };
    let year: i32 = my[0..4].parse().unwrap_or(2027);
    let month: u32 = my[5..7].parse().unwrap_or(1);
    let start = NaiveDate::from_ymd_opt(year, month, 1).unwrap_or_else(|| Utc::now().date_naive());
    let last_day = yearcraft_shared::calc::days_in_month(year, month);
    let end = NaiveDate::from_ymd_opt(year, month, last_day).unwrap_or(start);

    match yearcraft_db::get_monthly_summary(pool, user_id, &my, start, end).await {
        Ok(summary) => (StatusCode::OK, Json(summary)).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to compute monthly summary.",
        ),
    }
}

#[derive(Deserialize)]
pub struct LocalePrefsBody {
    pub currency: String,
    pub planning_year: i16,
}

pub async fn get_locale_prefs(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::get_user_locale_prefs(pool, user_id).await {
        Ok((currency, planning_year)) => (
            StatusCode::OK,
            Json(json!({ "currency": currency, "planning_year": planning_year })),
        )
            .into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to load locale preferences.",
        ),
    }
}

pub async fn update_locale_prefs(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<LocalePrefsBody>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let allowed = yearcraft_shared::CURRENCIES
        .iter()
        .any(|(code, _, _, _)| code.eq_ignore_ascii_case(&req.currency));
    if !allowed {
        return json_error(StatusCode::BAD_REQUEST, "Unsupported currency code.");
    }
    let code = req.currency.to_ascii_uppercase();
    match yearcraft_db::update_user_locale_prefs(pool, user_id, &code, req.planning_year).await {
        Ok(_) => (
            StatusCode::OK,
            Json(json!({ "currency": code, "planning_year": req.planning_year.clamp(2024, 2035) })),
        )
            .into_response(),
        Err(sqlx::Error::RowNotFound)=>json_error(StatusCode::CONFLICT,"Currency cannot change while financial records exist. YearCraft does not convert balances."),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to save locale preferences.",
        ),
    }
}

/// Export authenticated user's financial transactions as formula-safe CSV (`GET /api/finances/export.csv`).
pub async fn export_finances_csv(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let Ok((currency, _)) = yearcraft_db::get_user_locale_prefs(pool, user_id).await else {
        return json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Currency unavailable. Retry export later.",
        );
    };
    match yearcraft_db::list_transactions(pool, user_id).await {
        Ok(txs) => {
            let mut csv = String::from("date,type,category,amount,currency,description\n");
            for tx in txs {
                let kind = if tx.is_income { "income" } else { "expense" };
                let desc = tx.description.as_deref().unwrap_or("");
                csv.push_str(&format!(
                    "{},{},{},{},{},{}\n",
                    tx.occurred_on,
                    kind,
                    yearcraft_shared::sanitize_csv_cell(&tx.category),
                    tx.amount.round_dp(2),
                    yearcraft_shared::sanitize_csv_cell(&currency),
                    yearcraft_shared::sanitize_csv_cell(desc),
                ));
            }
            (
                StatusCode::OK,
                [
                    (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
                    (
                        header::CONTENT_DISPOSITION,
                        "attachment; filename=\"yearcraft-finances.csv\"",
                    ),
                ],
                csv,
            )
                .into_response()
        }
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to export transactions.",
        ),
    }
}

/// Export all authenticated user data as JSON (excludes password/session hashes).
pub async fn export_account_data(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let Ok((
        prefs,
        tasks,
        habits,
        goals,
        events,
        transactions,
        workouts,
        meals,
        content,
        vision,
        resets,
    )) = (async {
        let prefs = yearcraft_db::get_preferences(pool, user_id).await?;
        let tasks = yearcraft_db::list_tasks(pool, user_id, None).await?;
        let habits = yearcraft_db::list_habits(pool, user_id, Utc::now().date_naive()).await?;
        let goals = yearcraft_db::list_goals(pool, user_id).await?;
        let events = yearcraft_db::list_calendar_events(pool, user_id).await?;
        let transactions = yearcraft_db::list_transactions(pool, user_id).await?;
        let workouts = yearcraft_db::list_workouts(pool, user_id).await?;
        let meals = yearcraft_db::list_meals(pool, user_id).await?;
        let content = yearcraft_db::list_content_items(pool, user_id).await?;
        let vision = yearcraft_db::list_vision_items(pool, user_id).await?;
        let resets = yearcraft_db::list_monthly_resets(pool, user_id).await?;
        Ok::<_, sqlx::Error>((
            prefs,
            tasks,
            habits,
            goals,
            events,
            transactions,
            workouts,
            meals,
            content,
            vision,
            resets,
        ))
    })
    .await
    else {
        return json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Could not read the full account. Retry export later.",
        );
    };

    let intelligence = match sqlx::query_scalar::<_, serde_json::Value>(
        "SELECT jsonb_build_object(
        'books',(SELECT jsonb_agg(b) FROM reading_books b WHERE user_id=$1),
        'balance',(SELECT jsonb_agg(b) FROM balance_weeks b WHERE user_id=$1),
        'appearance',(SELECT to_jsonb(p) FROM user_environment_prefs p WHERE user_id=$1),
        'note_history',(SELECT jsonb_agg(n.previous) FROM private_note_history n WHERE user_id=$1),
        'private_notes',(SELECT jsonb_agg(n) FROM private_notes n WHERE user_id=$1),
        'health_logs',(SELECT jsonb_agg(h) FROM health_logs h WHERE user_id=$1),
        'daily_moods',(SELECT jsonb_agg(m) FROM daily_moods m WHERE user_id=$1),
        'personal_targets',(SELECT to_jsonb(t) FROM user_personal_targets t WHERE user_id=$1),
        'custom_targets',(SELECT to_jsonb(t) FROM user_custom_targets t WHERE user_id=$1),
        'wellness_preferences',(SELECT to_jsonb(w) FROM wellness_prefs w WHERE user_id=$1),
        'wellness_reminders',(SELECT jsonb_agg(w) FROM wellness_reminder_events w WHERE user_id=$1),
        'journal_entries',(SELECT jsonb_agg(j) FROM journal_entries j WHERE user_id=$1),
        'journal_versions',(SELECT jsonb_agg(j) FROM journal_versions j WHERE user_id=$1),
        'learning_records',(SELECT jsonb_agg(r) FROM learning_records r WHERE user_id=$1),
        'learning_steps',(SELECT jsonb_agg(s) FROM learning_steps s WHERE user_id=$1),
        'study',(SELECT jsonb_agg(jsonb_build_object('task',id,'course',course_id,'stage',study_stage,'until',study_until,'closed',study_closed,'previous',follows_task,'recall',recall)) FROM tasks WHERE user_id=$1 AND study_stage IS NOT NULL),
        'habit_history',(SELECT jsonb_agg(l) FROM habit_logs l WHERE user_id=$1),
        'task_templates',(SELECT jsonb_agg(t) FROM task_templates t WHERE user_id=$1),
        'hidden_home',(SELECT hidden_home FROM user_preferences WHERE user_id=$1),
        'effort_forecasts',(SELECT jsonb_agg(e) FROM effort_forecasts e WHERE user_id=$1),
        'planning_preferences',(SELECT to_jsonb(a) FROM planning_preferences a WHERE user_id=$1),
        'notifications',(SELECT jsonb_agg(n) FROM planning_notices n WHERE user_id=$1),
        'accounts',(SELECT jsonb_agg(a) FROM cash_accounts a WHERE user_id=$1),
        'cash_rules',(SELECT jsonb_agg(r) FROM cash_rules r WHERE user_id=$1),
        'budgets',(SELECT jsonb_agg(b) FROM budgets b WHERE user_id=$1),
         'debts',(SELECT jsonb_agg(d) FROM debts d WHERE user_id=$1),
        'movements',(SELECT jsonb_agg(m) FROM cash_movements m WHERE user_id=$1),
        'contributions',(SELECT jsonb_agg(c) FROM savings_entries c WHERE user_id=$1),
        'hours',(SELECT to_jsonb(h) FROM work_hours h WHERE user_id=$1),
        'plans',(SELECT jsonb_agg(jsonb_build_object('id',id,'estimate',estimate_minutes,'dependency',prerequisite,'goal_id',goal_id,'project_milestone',project_milestone)) FROM tasks WHERE user_id=$1),
        'projects',(SELECT jsonb_agg(p) FROM projects p WHERE user_id=$1),
        'project_tasks',(SELECT jsonb_agg(jsonb_build_object('task',id,'project',project_id)) FROM tasks WHERE user_id=$1 AND project_id IS NOT NULL),
        'goal_links',(SELECT jsonb_agg(jsonb_build_object('goal',id,'habit',habit_id,'savings',savings_id,'project',project)) FROM goals WHERE user_id=$1),
        'calendar_links',(SELECT jsonb_agg(jsonb_build_object('id',id,'task_id',task_id)) FROM calendar_events WHERE user_id=$1 AND task_id IS NOT NULL),
        'job',(SELECT to_jsonb(j)-'lease' FROM intelligence_jobs j WHERE user_id=$1),
        'preferences',(SELECT to_jsonb(p) FROM intelligence_prefs p WHERE user_id=$1),
        'savings_goals',(SELECT jsonb_agg(g) FROM savings_goals g WHERE user_id=$1),
        'reviews',(SELECT jsonb_agg(r) FROM period_reviews r WHERE user_id=$1),
        'history',(SELECT jsonb_agg(i) FROM insights i WHERE user_id=$1),
        'feedback',(SELECT jsonb_agg(f) FROM recommendation_feedback f WHERE user_id=$1),
        'focus_sessions',(SELECT jsonb_agg(s) FROM focus_sessions s WHERE user_id=$1))",
    )
    .bind(user_id)
    .fetch_one(pool)
    .await
    {
        Ok(v) => v,
        Err(_) => return json_error(StatusCode::INTERNAL_SERVER_ERROR, "Export failed."),
    };
    let payload = json!({
        "intelligence":intelligence,"exported_at": Utc::now(),
        "user_id": user_id,
        "preferences": prefs,
        "tasks": tasks,
        "habits": habits,
        "goals": goals,
        "calendar_events": events,
        "transactions": transactions,
        "workouts": workouts,
        "meals": meals,
        "content_items": content,
        "vision_board_items": vision,
        "monthly_resets": resets,
    });
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/json; charset=utf-8"),
            (header::CACHE_CONTROL, "private, no-store"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"yearcraft-export.json\"",
            ),
        ],
        payload.to_string(),
    )
        .into_response()
}

/// Permanently delete the authenticated user's account and all cascaded data.
pub async fn delete_account(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::delete_user(pool, user_id).await {
        Ok(true) => {
            let cookie = clear_session_cookie(state.cookie_secure);
            (
                StatusCode::OK,
                [(header::SET_COOKIE, cookie)],
                Json(json!({ "deleted": true })),
            )
                .into_response()
        }
        Ok(false) => json_error(StatusCode::NOT_FOUND, "Account not found."),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to delete account.",
        ),
    }
}

pub async fn get_environment_prefs(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::get_environment_prefs(pool, user_id).await {
        Ok(prefs) => (StatusCode::OK, Json(prefs)).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to load environment preferences.",
        ),
    }
}

pub async fn update_environment_prefs(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<yearcraft_shared::environment::EnvironmentPreferences>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    if !matches!(
        req.palette.as_str(),
        "natural" | "grove" | "glacier" | "clay"
    ) {
        return json_error(StatusCode::BAD_REQUEST, "Unknown palette.");
    }
    match yearcraft_db::upsert_environment_prefs(pool, user_id, &req).await {
        Ok(prefs) => (StatusCode::OK, Json(prefs)).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to save environment preferences.",
        ),
    }
}

#[derive(Deserialize)]
pub struct WeatherQuery {
    pub lat: f64,
    pub lon: f64,
    pub tz: Option<String>,
    pub label: Option<String>,
}

/// Privacy-safe cached Open-Meteo proxy endpoint.
/// Rounds coordinates to ~11 km and never stores or logs exact location.
pub async fn get_weather(State(state): State<AppState>, Query(q): Query<WeatherQuery>) -> Response {
    if !q.lat.is_finite() || !q.lon.is_finite() || q.lat.abs() > 85.0 || q.lon.abs() > 180.0 {
        return json_error(StatusCode::BAD_REQUEST, "Invalid approximate coordinates.");
    }
    let tz = q.tz.unwrap_or_else(|| "auto".to_string());
    let label = q.label.unwrap_or_default();
    match state
        .weather_cache
        .fetch_weather(q.lat, q.lon, &tz, &label)
        .await
    {
        Some(snapshot) => (StatusCode::OK, Json(snapshot)).into_response(),
        None => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({
                "available": false,
                "error": "Weather data is currently unavailable. Falling back to local time."
            })),
        )
            .into_response(),
    }
}

#[derive(Deserialize)]
pub struct GeocodeQuery {
    pub q: String,
}

/// Privacy-safe cached Open-Meteo Geocoding proxy (no API key required).
pub async fn geocode_city(
    State(state): State<AppState>,
    Query(q): Query<GeocodeQuery>,
) -> Response {
    match state.weather_cache.search_cities(&q.q).await {
        Ok(results) => (StatusCode::OK, Json(results)).into_response(),
        Err(msg) => json_error(StatusCode::SERVICE_UNAVAILABLE, msg),
    }
}

/// Generate real, explainable recommendations strictly from the authenticated user's records.
pub async fn get_recommendations(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match crate::insights::visible(pool, user_id).await {
        Ok(recs) => Json(recs).into_response(),
        Err(_) => json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Recommendations are refreshing. Please retry.",
        ),
    }
}

#[derive(Deserialize)]
pub struct RecommendationFeedbackBody {
    pub rec_key: Uuid,
    pub title: Option<String>,
    pub status: String,
}

/// Persist accept / dismiss / snooze feedback for a recommendation key.
pub async fn submit_recommendation_feedback(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<RecommendationFeedbackBody>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match crate::decision::apply(
        pool,
        user_id,
        body.rec_key,
        &body.status,
        body.title.as_deref(),
    )
    .await
    {
        Ok(()) => Json(json!({"ok":true})).into_response(),
        Err(sqlx::Error::RowNotFound) => json_error(
            StatusCode::CONFLICT,
            "This suggestion has changed or the action is invalid. Refresh and try again.",
        ),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not save this action.",
        ),
    }
}

/// Pure exact-Decimal savings scenario simulator (never mutates user data).
pub async fn simulate_savings(
    Json(input): Json<yearcraft_shared::intelligence::SavingsSimulationInput>,
) -> Response {
    if input.months_remaining > 1200
        || [
            input.target_amount,
            input.current_saved,
            input.monthly_contribution,
        ]
        .iter()
        .any(|v| {
            v.is_sign_negative()
                || v.round_dp(2) != *v
                || *v >= rust_decimal::Decimal::from(1_000_000_000_000i64)
        })
    {
        return json_error(StatusCode::BAD_REQUEST, "Invalid savings scenario.");
    }
    let res = yearcraft_shared::intelligence::simulate_savings(&input);
    (StatusCode::OK, Json(res)).into_response()
}

pub async fn get_intelligence_prefs(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::get_intelligence_prefs(pool, user_id).await {
        Ok(prefs) => (StatusCode::OK, Json(prefs)).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to load intelligence preferences.",
        ),
    }
}

pub async fn update_intelligence_prefs(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<yearcraft_shared::intelligence::IntelligencePreferences>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::upsert_intelligence_prefs(pool, user_id, &req).await {
        Ok(prefs) => (StatusCode::OK, Json(prefs)).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to save intelligence preferences.",
        ),
    }
}

pub async fn reset_recommendation_feedback(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::clear_recommendation_feedback(pool, user_id).await {
        Ok(removed) => (StatusCode::OK, Json(json!({ "removed": removed }))).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to reset recommendation history.",
        ),
    }
}

pub async fn list_focus_sessions(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::list_focus_sessions(pool, user_id).await {
        Ok(list) => (StatusCode::OK, Json(list)).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to load focus sessions.",
        ),
    }
}

pub async fn create_focus_session(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<yearcraft_shared::CreateFocusSessionRequest>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    if !matches!(
        req.mode.trim(),
        "pomodoro" | "deep_work" | "break" | "stopwatch"
    ) {
        return json_error(StatusCode::BAD_REQUEST, "Invalid focus mode.");
    }
    let elapsed = (req.ended_at - req.started_at).num_milliseconds();
    if req.owner != user_id
        || !(60000..=172800000).contains(&elapsed)
        || !(0..elapsed).contains(&req.paused_ms)
        || !(0..=10000).contains(&req.interruptions)
        || !(1..=1440).contains(&req.actual_minutes)
        || (elapsed - req.paused_ms) / 60000 != i64::from(req.actual_minutes)
        || !(0..=480).contains(&req.planned_minutes)
        || req.ended_at > Utc::now() + chrono::Duration::minutes(2)
        || req.notes.as_ref().is_some_and(|n| n.chars().count() > 2000)
    {
        return json_error(
            StatusCode::BAD_REQUEST,
            "Check the timer, account and session length.",
        );
    }
    match yearcraft_db::create_focus_session(pool, user_id, &req).await {
        Ok(s) => (StatusCode::CREATED, Json(s)).into_response(),
        Err(sqlx::Error::RowNotFound) => {
            json_error(StatusCode::CONFLICT, "Check the linked task and session.")
        }
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to save focus session.",
        ),
    }
}

pub async fn delete_focus_session(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(session_id): Path<Uuid>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::delete_focus_session(pool, user_id, session_id).await {
        Ok(true) => StatusCode::NO_CONTENT.into_response(),
        Ok(false) => json_error(StatusCode::NOT_FOUND, "Focus session not found."),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to delete focus session.",
        ),
    }
}

pub async fn get_personal_targets(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::get_personal_targets(pool, user_id).await {
        Ok(t) => (StatusCode::OK, Json(t)).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to load personal targets.",
        ),
    }
}

pub async fn update_personal_targets(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<yearcraft_shared::PersonalTargets>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::upsert_personal_targets(pool, user_id, &req).await {
        Ok(t) => (StatusCode::OK, Json(t)).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to save personal targets.",
        ),
    }
}

pub async fn get_wellness_prefs(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::get_wellness_prefs(pool, user_id).await {
        Ok(p) => (StatusCode::OK, Json(p)).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to load wellness schedule.",
        ),
    }
}

pub async fn update_wellness_prefs(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<yearcraft_shared::wellness::WellnessSchedulePrefs>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::upsert_wellness_prefs(pool, user_id, &req).await {
        Ok(p) => (StatusCode::OK, Json(p)).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to save wellness schedule.",
        ),
    }
}

#[derive(Deserialize)]
pub struct WellnessEventBody {
    pub kind: String,
    pub action: String,
}

pub async fn list_wellness_events(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::list_wellness_events(pool, user_id).await {
        Ok(rows) => {
            let items: Vec<_> = rows
                .into_iter()
                .map(|(id, kind, action, created_at)| {
                    json!({ "id": id, "kind": kind, "action": action, "created_at": created_at })
                })
                .collect();
            (StatusCode::OK, Json(items)).into_response()
        }
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to load wellness history.",
        ),
    }
}

pub async fn create_wellness_event(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<WellnessEventBody>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let action = body.action.trim().to_ascii_lowercase();
    if !matches!(action.as_str(), "completed" | "snoozed" | "dismissed") {
        return json_error(StatusCode::BAD_REQUEST, "Invalid reminder action.");
    }
    match yearcraft_db::log_wellness_event(pool, user_id, &body.kind, &action).await {
        Ok(_) => (StatusCode::CREATED, Json(json!({ "ok": true }))).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to log reminder action.",
        ),
    }
}

#[derive(Deserialize)]
pub struct PushSubscriptionBody {
    pub endpoint: String,
    pub p256dh: String,
    pub auth: String,
}

#[derive(Deserialize)]
pub struct PushUnsubscribeBody {
    pub endpoint: String,
}

pub async fn subscribe_push(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<PushSubscriptionBody>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    if let Err(msg) = crate::push::validate_push_endpoint(&body.endpoint) {
        return json_error(StatusCode::BAD_REQUEST, msg);
    }
    let ua = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    match yearcraft_db::upsert_push_subscription(
        pool,
        user_id,
        &body.endpoint,
        &body.p256dh,
        &body.auth,
        ua,
    )
    .await
    {
        Ok(_) => (StatusCode::OK, Json(json!({ "subscribed": true }))).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to save push subscription.",
        ),
    }
}

pub async fn unsubscribe_push(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<PushUnsubscribeBody>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::delete_push_subscription(pool, user_id, &body.endpoint).await {
        Ok(_) => (StatusCode::OK, Json(json!({ "unsubscribed": true }))).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to remove push subscription.",
        ),
    }
}

/// Expose only the configured VAPID public key (never the private key).
pub async fn vapid_public_key() -> Response {
    match crate::push::vapid_public_key() {
        Some(key) => (StatusCode::OK, Json(json!({ "public_key": key }))).into_response(),
        None => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({
                "configured": false,
                "error": "Web Push VAPID keys are not configured yet."
            })),
        )
            .into_response(),
    }
}

/// Send an immediate encrypted test Web Push notification to all subscriptions owned by the caller.
pub async fn send_test_push(State(state): State<AppState>, headers: HeaderMap) -> Response {
    use sqlx::Row;
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let subs = match sqlx::query(
        "SELECT endpoint, p256dh, auth_secret FROM push_subscriptions WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
    {
        Ok(rows) => rows,
        Err(_) => {
            return json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Failed to load push subscriptions.",
            )
        }
    };
    if subs.is_empty() {
        return json_error(
            StatusCode::BAD_REQUEST,
            "No browser push subscriptions registered yet. Enable notifications first.",
        );
    }
    let payload = json!({
        "title": "Year Craft · Test Notification",
        "body": "Sprout says hello! Background Web Push is working.",
        "url": "/Health.rs"
    })
    .to_string();

    let mut sent = 0usize;
    let mut expired = 0usize;
    let mut failed = 0usize;
    for row in subs {
        let ep: String = row.get("endpoint");
        let p256dh: String = row.get("p256dh");
        let auth: String = row.get("auth_secret");
        match crate::push::send_encrypted_push(&ep, &p256dh, &auth, &payload).await {
            Ok(true) => sent += 1,
            Ok(false) => {
                expired += 1;
                let _ = yearcraft_db::delete_push_subscription(pool, user_id, &ep).await;
            }
            Err(_) => failed += 1,
        }
    }
    (
        StatusCode::OK,
        Json(json!({ "sent": sent, "expired_removed": expired, "failed": failed })),
    )
        .into_response()
}
pub async fn get_predictions(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let sql = "SELECT jsonb_build_object(
        'summaries', coalesce((
            SELECT jsonb_agg(s ORDER BY s.category, s.model_version)
            FROM (
                SELECT category,
                       model_version,
                       'currency' AS unit,
                       count(*) FILTER (WHERE status = 'evaluated') AS evaluated_count,
                       count(*) FILTER (WHERE status = 'pending') AS pending_count,
                       count(*) FILTER (WHERE status = 'expired') AS expired_count,
                       round(avg(abs(signed_error)) FILTER (WHERE status = 'evaluated'), 2) AS mae,
                       round(sqrt(avg(signed_error * signed_error) FILTER (WHERE status = 'evaluated')), 2) AS rmse,
                       round(avg(signed_error) FILTER (WHERE status = 'evaluated'), 2) AS bias,
                       CASE WHEN count(*) FILTER (WHERE status = 'evaluated') < 3 THEN 'insufficient_data'
                            ELSE 'limited_evidence' END AS evidence_quality
                FROM intelligence_predictions
                WHERE user_id = $1
                GROUP BY category, model_version
                UNION ALL
                SELECT 'task_effort' AS category,
                       e.model AS model_version,
                       'minutes' AS unit,
                       count(*) AS evaluated_count,
                       (SELECT count(*) FROM effort_forecasts ef WHERE ef.user_id = $1) - count(*) AS pending_count,
                       0::bigint AS expired_count,
                       round(avg(abs(e.predicted - e.observed))::numeric, 2) AS mae,
                       round(sqrt(avg(power((e.predicted - e.observed)::numeric, 2))), 2) AS rmse,
                       round(avg(e.predicted - e.observed)::numeric, 2) AS bias,
                       CASE WHEN count(*) < 3 THEN 'insufficient_data'
                            ELSE 'limited_evidence' END AS evidence_quality
                FROM effort_results e
                WHERE e.user_id = $1
                GROUP BY e.model
            ) s
        ), '[]'::jsonb),
        'recent', coalesce((
            SELECT jsonb_agg(r)
            FROM (
                SELECT category, subject_key, model_version, horizon_date,
                       predicted_value, lower_bound, upper_bound,
                       actual_value, signed_error, evidence_quality,
                       assumptions, status
                FROM intelligence_predictions
                WHERE user_id = $1
                ORDER BY issued_at DESC, horizon_date DESC
                LIMIT 50
            ) r
        ), '[]'::jsonb)
    )";
    match sqlx::query_scalar::<_, serde_json::Value>(sql)
        .bind(id)
        .fetch_one(pool)
        .await
    {
        Ok(data) => Json(data).into_response(),
        Err(_) => json_error(StatusCode::SERVICE_UNAVAILABLE, "Predictions unavailable."),
    }
}

pub async fn get_history(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match sqlx::query_scalar::<_,serde_json::Value>("SELECT jsonb_build_object('reviews',coalesce((SELECT jsonb_agg(r ORDER BY ends_before DESC) FROM (SELECT DISTINCT ON(period) period,starts_on,ends_before,completed_tasks,focus_minutes,milestones FROM period_reviews WHERE user_id=$1 ORDER BY period,starts_on DESC) r),'[]'), 'history',coalesce((SELECT jsonb_agg(h) FROM (SELECT id,version,valid_until,generated_at,status,payload,operation,undone_at IS NOT NULL AS undone,coalesce(undone_at IS NULL AND executed_at>now()-interval '7 days' AND operation IS NOT NULL,false) AS reversible,previous_value,coalesce(result_snapshot->>'title',result_snapshot->>'name') AS result_name
        FROM insights WHERE user_id=$1 AND (NOT current_version OR status NOT IN ('new','active','viewed') OR executed_at IS NOT NULL)
        ORDER BY generated_at DESC,version DESC LIMIT 100) h),'[]'))").bind(id).fetch_one(pool).await{
        Ok(rows)=>Json(rows).into_response(),
        Err(_)=>json_error(StatusCode::SERVICE_UNAVAILABLE,"History unavailable.")
    }
}

pub async fn planning(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match sqlx::query_scalar::<_,sqlx::types::Json<yearcraft_shared::PlanningData>>("SELECT jsonb_build_object('templates',coalesce((SELECT jsonb_agg(jsonb_build_array(id,title) ORDER BY title) FROM task_templates WHERE user_id=$1),'[]'),'hours',(SELECT to_jsonb(h) FROM work_hours h WHERE user_id=$1),'tasks',coalesce((SELECT jsonb_agg(jsonb_build_object('id',id,'estimate_minutes',estimate_minutes,'prerequisite',prerequisite,'priority',priority,'due_date',due_date)) FROM tasks WHERE user_id=$1 AND NOT completed),'[]'))").bind(id).fetch_one(pool).await{
        Ok(v)=>Json(v.0).into_response(),Err(_)=>json_error(StatusCode::SERVICE_UNAVAILABLE,"Could not load planning details.")
    }
}

pub async fn change_plan(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(change): Json<yearcraft_shared::PlanningChange>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    use yearcraft_shared::PlanningChange::*;
    let result:Result<(),sqlx::Error>=async{
        let mut tx=pool.begin().await?;
        sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE").bind(id).fetch_one(&mut *tx).await?;
        match change{
            Hours(h) if h.starts!=h.ends&&(1..=60).contains(&h.pause)&&(1..=7).contains(&h.weekdays.len())&&h.weekdays.bytes().all(|d|(b'1'..=b'7').contains(&d))=>{
                sqlx::query("INSERT INTO work_hours(user_id,starts,ends,weekdays,pause) VALUES($1,$2,$3,$4,$5) ON CONFLICT(user_id) DO UPDATE SET starts=$2,ends=$3,weekdays=$4,pause=$5").bind(id).bind(h.starts).bind(h.ends).bind(h.weekdays).bind(h.pause).execute(&mut *tx).await?;
            }
            Disable=>{sqlx::query("DELETE FROM work_hours WHERE user_id=$1").bind(id).execute(&mut *tx).await?;}
            SaveTemplate(source)=>{
              sqlx::query("INSERT INTO task_templates(user_id,title,notes,priority,category,tags,estimate_minutes)
               SELECT user_id,title,notes,priority,category,tags,estimate_minutes FROM tasks WHERE user_id=$1 AND id=$2
               ON CONFLICT(user_id,title) DO NOTHING RETURNING id").bind(id).bind(source).fetch_one(&mut *tx).await?;
            }
            UseTemplate(template)=>{
              sqlx::query("INSERT INTO tasks(user_id,title,notes,priority,category,tags,estimate_minutes)
               SELECT user_id,title,notes,priority,category,tags,estimate_minutes FROM task_templates WHERE user_id=$1 AND id=$2 RETURNING id").bind(id).bind(template).fetch_one(&mut *tx).await?;
            }
            DeleteTemplate(template)=>{
              sqlx::query("DELETE FROM task_templates WHERE user_id=$1 AND id=$2 RETURNING id").bind(id).bind(template).fetch_one(&mut *tx).await?;
            }
            Organize{ids,edit} if (1..=100).contains(&ids.len())=>{
              use yearcraft_shared::TaskEdit;
              let updated=match edit {
               TaskEdit::Parent(parent)=>sqlx::query("WITH RECURSIVE ancestors AS (
                SELECT id,parent_id FROM tasks WHERE user_id=$1 AND id=$3
                UNION SELECT t.id,t.parent_id FROM tasks t JOIN ancestors a ON t.id=a.parent_id WHERE t.user_id=$1)
                UPDATE tasks SET parent_id=$3,updated_at=now() WHERE user_id=$1 AND id=ANY($2)
                AND ($3 IS NULL OR EXISTS(SELECT FROM ancestors)) AND NOT EXISTS(SELECT FROM ancestors WHERE id=ANY($2))")
                 .bind(id).bind(&ids).bind(parent).execute(&mut *tx).await?,
               TaskEdit::Category(name) if name.chars().count()<=60=>sqlx::query("UPDATE tasks SET category=$3,updated_at=now() WHERE user_id=$1 AND id=ANY($2)").bind(id).bind(&ids).bind(name.trim()).execute(&mut *tx).await?,
               TaskEdit::Tags(mut tags) if tags.len()<=12&&tags.iter().all(|s|!s.trim().is_empty()&&s.chars().count()<=32)=>{
                 tags=tags.into_iter().map(|s|s.trim().to_lowercase()).collect();
                 tags.sort();tags.dedup();
                 sqlx::query("UPDATE tasks SET tags=$3,updated_at=now() WHERE user_id=$1 AND id=ANY($2)").bind(id).bind(&ids).bind(tags).execute(&mut *tx).await?
               },
               TaskEdit::Priority(value) if (0..=2).contains(&value)=>sqlx::query("UPDATE tasks SET priority=$3,updated_at=now() WHERE user_id=$1 AND id=ANY($2)").bind(id).bind(&ids).bind(value).execute(&mut *tx).await?,
               TaskEdit::StopRepeating=>sqlx::query("UPDATE tasks SET recurrence=NULL,updated_at=now() WHERE user_id=$1 AND id=ANY($2) AND NOT completed").bind(id).bind(&ids).execute(&mut *tx).await?,
               _=>return Err(sqlx::Error::RowNotFound),
              };
              if updated.rows_affected()!=ids.len() as u64{return Err(sqlx::Error::RowNotFound)}
            }
            Task(t) if (0..=2).contains(&t.priority)&&t.estimate_minutes.is_none_or(|v|(1..=43200).contains(&v))=>{
                sqlx::query("WITH RECURSIVE chain AS (SELECT id,prerequisite FROM tasks WHERE user_id=$1 AND id=$3
                  UNION SELECT t.id,t.prerequisite FROM tasks t JOIN chain ON chain.prerequisite=t.id WHERE t.user_id=$1)
                  UPDATE tasks SET prerequisite=$3,estimate_minutes=$4,priority=$5,due_date=$6,updated_at=now()
                  WHERE user_id=$1 AND id=$2 AND NOT completed AND ($3 IS NULL OR EXISTS(SELECT FROM chain))
                  AND NOT EXISTS(SELECT FROM chain WHERE id=$2) RETURNING id")
                  .bind(id).bind(t.id).bind(t.prerequisite).bind(t.estimate_minutes).bind(t.priority).bind(t.due_date).fetch_one(&mut *tx).await?;
            }
            _=>return Err(sqlx::Error::RowNotFound)
        }
        tx.commit().await
    }.await;
    match result {
        Ok(()) => Json(json!({"ok":true})).into_response(),
        Err(sqlx::Error::RowNotFound) => json_error(
            StatusCode::BAD_REQUEST,
            "Check the selected records, values and dates. Circular dependencies or parent links are not allowed.",
        ),
        Err(_) => json_error(StatusCode::SERVICE_UNAVAILABLE, "Could not save this plan."),
    }
}

pub async fn goal_links(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let result:Result<yearcraft_shared::LinkChoices,sqlx::Error>=async{
 let plans=sqlx::query_as::<_,(Uuid,Vec<Uuid>,Option<Uuid>,Option<Uuid>,String)>("SELECT g.id,ARRAY(SELECT id FROM tasks WHERE user_id=$1 AND goal_id=g.id ORDER BY id),habit_id,savings_id,coalesce(project,'') FROM goals g WHERE user_id=$1").bind(id).fetch_all(pool).await?.into_iter().map(|(goal,tasks,habit,savings,project)|yearcraft_shared::GoalLinks{goal,tasks,habit,savings,project}).collect();
 Ok(yearcraft_shared::LinkChoices{plans,
 tasks:sqlx::query_as("SELECT id,title FROM tasks WHERE user_id=$1 ORDER BY completed,title").bind(id).fetch_all(pool).await?,
 habits:sqlx::query_as("SELECT id,name FROM habits WHERE user_id=$1 ORDER BY name").bind(id).fetch_all(pool).await?,
 savings:sqlx::query_as("SELECT id,title FROM savings_goals WHERE user_id=$1 ORDER BY title").bind(id).fetch_all(pool).await?})
 }.await;
    match result {
        Ok(data) => Json(data).into_response(),
        Err(_) => json_error(StatusCode::SERVICE_UNAVAILABLE, "Could not load links."),
    }
}

pub async fn save_links(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(plan): Json<yearcraft_shared::GoalLinks>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let result:Result<(),sqlx::Error>=async{
 if plan.tasks.len()>500||plan.project.chars().count()>80||plan.project.chars().any(char::is_control){return Err(sqlx::Error::RowNotFound)}
 let mut tx=pool.begin().await?;
 if !plan.project.trim().is_empty(){
 sqlx::query("INSERT INTO projects(user_id,name) VALUES($1,$2) ON CONFLICT(user_id,name) DO NOTHING").bind(id).bind(plan.project.trim()).execute(&mut *tx).await?;
 }
 sqlx::query("UPDATE goals SET habit_id=$3,savings_id=$4,project=nullif(trim($5),'') WHERE user_id=$1 AND id=$2
 AND ($3 IS NULL OR EXISTS(SELECT FROM habits WHERE user_id=$1 AND id=$3))
 AND ($4 IS NULL OR EXISTS(SELECT FROM savings_goals WHERE user_id=$1 AND id=$4)) RETURNING id")
 .bind(id).bind(plan.goal).bind(plan.habit).bind(plan.savings).bind(plan.project.trim()).fetch_one(&mut *tx).await?;
 sqlx::query("UPDATE tasks SET goal_id=NULL WHERE user_id=$1 AND goal_id=$2 AND NOT(id=ANY($3))").bind(id).bind(plan.goal).bind(&plan.tasks).execute(&mut *tx).await?;
 let count=sqlx::query("UPDATE tasks SET goal_id=$2 WHERE user_id=$1 AND id=ANY($3) AND (goal_id IS NULL OR goal_id=$2)").bind(id).bind(plan.goal).bind(&plan.tasks).execute(&mut *tx).await?.rows_affected();
 if count!=plan.tasks.len() as u64{return Err(sqlx::Error::RowNotFound)}
 tx.commit().await
 }.await;
    match result {
        Ok(()) => Json(json!({"ok":true})).into_response(),
        Err(sqlx::Error::RowNotFound) => json_error(
            StatusCode::BAD_REQUEST,
            "Check your links. Each task can belong to one goal.",
        ),
        Err(_) => json_error(StatusCode::SERVICE_UNAVAILABLE, "Could not save links."),
    }
}

pub async fn cash_book(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match crate::cash::book(pool, id).await {
        Ok(book) => Json(book).into_response(),
        Err(_) => json_error(StatusCode::SERVICE_UNAVAILABLE, "Unable to load balances."),
    }
}

pub async fn change_cash(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(change): Json<yearcraft_shared::cash::CashChange>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match crate::cash::save(pool, id, change).await {
        Ok(()) => Json(json!({"ok":true})).into_response(),
        Err(sqlx::Error::RowNotFound) => json_error(
            StatusCode::BAD_REQUEST,
            "Check the amount, date, account reserve, debt balance and destination.",
        ),
        Err(_) => json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Unable to confirm this entry. Refresh to check the saved record.",
        ),
    }
}
pub async fn day_plan(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match crate::planning::day(pool, id).await {
        Ok(data) => Json(data).into_response(),
        Err(_) => json_error(StatusCode::SERVICE_UNAVAILABLE, "Could not load your day."),
    }
}
pub async fn change_day_plan(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(action): Json<yearcraft_shared::planning::PlanChange>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match crate::planning::change(pool, id, action).await {
        Ok(()) => Json(json!({"ok":true})).into_response(),
        Err(sqlx::Error::RowNotFound) => {
            json_error(StatusCode::BAD_REQUEST, "Check the item and values.")
        }
        Err(_) => json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Could not save your change.",
        ),
    }
}
pub async fn get_custom_targets(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let items: Option<serde_json::Value> =
        sqlx::query_scalar("SELECT items_json FROM user_custom_targets WHERE user_id = $1")
            .bind(user_id)
            .fetch_optional(pool)
            .await
            .ok()
            .flatten();
    Json(items.unwrap_or_else(|| json!([]))).into_response()
}

pub async fn save_custom_targets(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(items): Json<Vec<(String, String, String)>>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_sid, user_id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let cleaned: Vec<(String, String, String)> = items
        .into_iter()
        .filter_map(|(name, amount, unit)| {
            let n = name.trim().chars().take(120).collect::<String>();
            if n.is_empty() {
                return None;
            }
            let a = amount.trim().chars().take(24).collect::<String>();
            let u = unit.trim().chars().take(32).collect::<String>();
            Some((
                n,
                if a.is_empty() { "1".into() } else { a },
                if u.is_empty() { "times".into() } else { u },
            ))
        })
        .take(100)
        .collect();
    let payload = json!(cleaned);
    match sqlx::query(
        "INSERT INTO user_custom_targets (user_id, items_json, updated_at)
         VALUES ($1, $2, now())
         ON CONFLICT (user_id) DO UPDATE
           SET items_json = EXCLUDED.items_json, updated_at = now()",
    )
    .bind(user_id)
    .bind(&payload)
    .execute(pool)
    .await
    {
        Ok(_) => Json(payload).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not save custom targets.",
        ),
    }
}

pub async fn projects(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, user) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let result: Result<yearcraft_shared::Portfolio, sqlx::Error> = async {
        let projects = sqlx::query_scalar::<_, sqlx::types::Json<yearcraft_shared::Project>>(
            "SELECT jsonb_build_object(
 'id',p.id,'name',p.name,'revision',p.revision,'archived',p.archived,
 'description',p.description,'deadline',p.deadline,'work',coalesce(counts.work,'[]'::jsonb),
 'goals',ARRAY(SELECT title FROM goals WHERE user_id=$1 AND project=p.name ORDER BY title),
 'tasks',ARRAY(SELECT id FROM tasks WHERE user_id=$1 AND project_id=p.id),
 'completed',counts.done,'total',counts.total)
 FROM projects p CROSS JOIN LATERAL (SELECT count(*) total,count(*) FILTER(WHERE t.completed) done,
 jsonb_agg(jsonb_build_object('id',t.id,'title',t.title,'completed',t.completed,'blocked_by',b.title,
 'estimate',t.estimate_minutes,'due',t.due_date,'finished',t.completed_at,'milestone',coalesce(t.project_id=p.id AND t.project_milestone,false),
 'minutes',(SELECT coalesce(sum(actual_minutes),0) FROM focus_sessions WHERE user_id=$1 AND task_id=t.id AND mode<>'break' AND actual_minutes>0 AND ended_at BETWEEN started_at AND now()))
 ORDER BY t.due_date NULLS LAST,t.title) work
 FROM tasks t LEFT JOIN goals g ON g.id=t.goal_id AND g.user_id=$1
 LEFT JOIN tasks b ON b.user_id=$1 AND b.id=t.prerequisite AND NOT b.completed
 WHERE t.user_id=$1 AND (t.project_id=p.id OR g.project=p.name)) counts
 WHERE p.user_id=$1 ORDER BY p.archived,p.name",
        )
        .bind(user)
        .fetch_all(pool)
        .await?
        .into_iter()
        .map(|j| j.0)
        .collect();
        let tasks =
            sqlx::query_as("SELECT id,title FROM tasks WHERE user_id=$1 ORDER BY completed,title")
                .bind(user)
                .fetch_all(pool)
                .await?;
        Ok(yearcraft_shared::Portfolio { projects, tasks })
    }
    .await;
    match result {
        Ok(data) => Json(data).into_response(),
        Err(_) => json_error(StatusCode::SERVICE_UNAVAILABLE, "Unable to load projects."),
    }
}
pub async fn save_project(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(edit): Json<yearcraft_shared::ProjectEdit>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, user) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let Ok(name) = yearcraft_shared::validation::validate_title(&edit.name, 80) else {
        return json_error(
            StatusCode::BAD_REQUEST,
            "Enter a project name up to 80 characters.",
        );
    };
    if edit.description.chars().count() > 2000
        || edit.markers.len() > edit.tasks.len()
        || edit.markers.iter().any(|id| !edit.tasks.contains(id))
    {
        return json_error(
            StatusCode::BAD_REQUEST,
            "Check project details and milestone assignments.",
        );
    }
    if edit.tasks.len() > 500 {
        return json_error(StatusCode::BAD_REQUEST, "Select up to 500 tasks.");
    }
    let result:Result<(),sqlx::Error>=async{
 let mut tx=pool.begin().await?;
 let id:Uuid=if let Some(id)=edit.id{
 sqlx::query_scalar("UPDATE projects SET name=$3,archived=$4,revision=revision+1,description=$6,deadline=$7 WHERE user_id=$1 AND id=$2 AND revision=$5 RETURNING id").bind(user).bind(id).bind(name).bind(edit.archived).bind(edit.revision).bind(edit.description).bind(edit.deadline).fetch_one(&mut *tx).await?
 }else{
 sqlx::query_scalar("INSERT INTO projects(user_id,name,description,deadline) VALUES($1,$2,$3,$4) RETURNING id").bind(user).bind(name).bind(edit.description).bind(edit.deadline).fetch_one(&mut *tx).await?
 };
 sqlx::query("UPDATE tasks SET project_id=NULL WHERE user_id=$1 AND project_id=$2 AND NOT(id=ANY($3))").bind(user).bind(id).bind(&edit.tasks).execute(&mut *tx).await?;
 let n=sqlx::query("UPDATE tasks SET project_id=$2,project_milestone=(id=ANY($4)) WHERE user_id=$1 AND id=ANY($3) AND (project_id IS NULL OR project_id=$2)").bind(user).bind(id).bind(&edit.tasks).bind(&edit.markers).execute(&mut *tx).await?.rows_affected();
 if n!=edit.tasks.len() as u64{return Err(sqlx::Error::RowNotFound)}
 tx.commit().await
 }.await;
    match result {
        Ok(()) => Json(json!({"ok":true})).into_response(),
        Err(e)
            if matches!(e, sqlx::Error::RowNotFound)
                || e.as_database_error()
                    .is_some_and(|d| d.is_unique_violation()) =>
        {
            json_error(
                StatusCode::CONFLICT,
                "Check the project name and task assignments. Reload for the latest version.",
            )
        }
        Err(_) => json_error(StatusCode::SERVICE_UNAVAILABLE, "Cannot save this project."),
    }
}

pub async fn books(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match sqlx::query_scalar::<_, sqlx::types::Json<yearcraft_shared::Book>>(
        "SELECT to_jsonb(b) FROM reading_books b WHERE user_id=$1 ORDER BY updated_at DESC",
    )
    .bind(id)
    .fetch_all(pool)
    .await
    {
        Ok(rows) => Json(rows).into_response(),
        Err(_) => json_error(StatusCode::SERVICE_UNAVAILABLE, "Cannot load library."),
    }
}
pub async fn save_book(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(mut b): Json<yearcraft_shared::Book>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    b.title = b.title.trim().into();
    b.author = b.author.trim().into();
    if b.title.is_empty()
        || b.title.chars().count() > 180
        || b.author.chars().count() > 120
        || !(1..=100000).contains(&b.pages)
        || !(0..=b.pages).contains(&b.page)
        || b.revision < 0
    {
        return json_error(StatusCode::BAD_REQUEST, "Check title and page numbers.");
    }
    match sqlx::query_scalar::<_,sqlx::types::Json<yearcraft_shared::Book>>("INSERT INTO reading_books AS b(user_id,id,title,author,pages,page)
SELECT $1,$2,$3,$4,$5,$6 WHERE $7::bigint=0 OR EXISTS(SELECT FROM reading_books WHERE user_id=$1 AND id=$2 AND revision=$7)
ON CONFLICT(user_id,id) DO UPDATE SET title=$3,author=$4,pages=$5,page=$6,revision=b.revision+1,updated_at=now() WHERE b.revision=$7 RETURNING to_jsonb(b)").bind(id).bind(b.id).bind(b.title).bind(b.author).bind(b.pages).bind(b.page).bind(b.revision).fetch_optional(pool).await{Ok(Some(row))=>Json(row).into_response(),Ok(None)=>json_error(StatusCode::CONFLICT,"This entry changed. Reload before saving."),Err(_)=>json_error(StatusCode::SERVICE_UNAVAILABLE,"Save failed. Please retry.")}
}
pub async fn balance(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let Ok(monday)=sqlx::query_scalar::<_,chrono::NaiveDate>("SELECT date_trunc('week',now() AT TIME ZONE coalesce(e.timezone,p.timezone))::date FROM user_preferences p LEFT JOIN user_environment_prefs e USING(user_id) WHERE p.user_id=$1").bind(id).fetch_one(pool).await else{return json_error(StatusCode::SERVICE_UNAVAILABLE,"Check your time zone.")};
    match sqlx::query_scalar::<_, sqlx::types::Json<yearcraft_shared::BalanceWeek>>(
        "SELECT to_jsonb(b) FROM balance_weeks b WHERE user_id=$1 ORDER BY week DESC LIMIT 53",
    )
    .bind(id)
    .fetch_all(pool)
    .await
    {
        Ok(rows) => Json(yearcraft_shared::BalanceLog {
            monday,
            weeks: rows.into_iter().map(|v| v.0).collect(),
        })
        .into_response(),
        Err(_) => json_error(StatusCode::SERVICE_UNAVAILABLE, "Cannot load balance."),
    }
}
pub async fn save_balance(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(mut b): Json<yearcraft_shared::BalanceWeek>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let Ok(monday)=sqlx::query_scalar::<_,chrono::NaiveDate>("SELECT date_trunc('week',now() AT TIME ZONE coalesce(e.timezone,p.timezone))::date FROM user_preferences p LEFT JOIN user_environment_prefs e USING(user_id) WHERE p.user_id=$1").bind(id).fetch_one(pool).await else{return json_error(StatusCode::SERVICE_UNAVAILABLE,"Check your time zone.")};
    b.intention = b.intention.trim().into();
    if b.week != monday
        || b.intention.chars().count() > 400
        || b.ratings.iter().any(|v| !(0..=10).contains(v))
        || b.revision < 0
    {
        return json_error(
            StatusCode::BAD_REQUEST,
            "Check ratings and reload if the week changed.",
        );
    }
    match sqlx::query_scalar::<_,sqlx::types::Json<yearcraft_shared::BalanceWeek>>("INSERT INTO balance_weeks AS b(user_id,week,ratings,intention)
SELECT $1,$2,$3,$4 WHERE $5::bigint=0 OR EXISTS(SELECT FROM balance_weeks WHERE user_id=$1 AND week=$2 AND revision=$5)
ON CONFLICT(user_id,week) DO UPDATE SET ratings=$3,intention=$4,revision=b.revision+1 WHERE b.revision=$5 RETURNING to_jsonb(b)").bind(id).bind(monday).bind(b.ratings.as_slice()).bind(b.intention).bind(b.revision).fetch_optional(pool).await{Ok(Some(row))=>Json(row).into_response(),Ok(None)=>json_error(StatusCode::CONFLICT,"This entry changed. Reload before saving."),Err(_)=>json_error(StatusCode::SERVICE_UNAVAILABLE,"Save failed. Please retry.")}
}

pub async fn search_records(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<yearcraft_shared::SearchRequest>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let term = req.term.trim();
    if term.is_empty()
        || term.chars().count() > 100
        || !yearcraft_shared::SearchRequest::AREAS.contains(&req.area.as_str())
    {
        return json_error(
            StatusCode::BAD_REQUEST,
            "Choose an area and enter 1–100 characters.",
        );
    }
    match sqlx::query_as::<_, (String, String, String, String)>(include_str!("search.sql"))
        .bind(id)
        .bind(req.area)
        .bind(term)
        .fetch_all(pool)
        .await
    {
        Ok(rows) => (
            [("Cache-Control", "private, no-store")],
            Json(
                rows.into_iter()
                    .map(
                        |(area, label, details, link)| yearcraft_shared::SearchResult {
                            area,
                            label,
                            details,
                            link,
                        },
                    )
                    .collect::<Vec<_>>(),
            ),
        )
            .into_response(),
        Err(_) => json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Search unavailable. Please try again.",
        ),
    }
}
pub async fn calendar_file(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match yearcraft_db::list_calendar_events(pool, id).await {
        Ok(rows) => (
            [
                ("Content-Type", "text/calendar; charset=utf-8"),
                ("Content-Disposition", "attachment; filename=yearcraft.ics"),
                ("Cache-Control", "private, no-store"),
            ],
            crate::ical::export(rows, Utc::now().naive_utc()),
        )
            .into_response(),
        Err(_) => json_error(StatusCode::SERVICE_UNAVAILABLE, "Could not export events."),
    }
}

pub async fn import_ledger(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<yearcraft_shared::ImportRequest>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, owner) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match crate::ledger::process(pool, owner, req).await {
        Ok(rows) => ([("Cache-Control", "private, no-store")], Json(rows)).into_response(),
        Err(e) => json_error(StatusCode::BAD_REQUEST, &e),
    }
}

pub async fn plan_habit(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(habit): Path<Uuid>,
    Json(plan): Json<yearcraft_shared::RoutinePlan>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let mut days = plan.weekdays.chars().collect::<Vec<_>>();
    days.sort_unstable();
    days.dedup();
    if plan
        .prompt_at
        .is_some_and(|t| chrono::Timelike::second(&t) != 0 || chrono::Timelike::nanosecond(&t) != 0)
        || plan.quantity_target.is_some() != plan.unit.is_some()
        || plan
            .quantity_target
            .is_some_and(|v| !(1..=1_000_000).contains(&v))
        || plan
            .unit
            .as_ref()
            .is_some_and(|u| u.trim().is_empty() || u.chars().count() > 24)
    {
        return json_error(
            StatusCode::BAD_REQUEST,
            "Provide a unit and a positive whole-number target up to 1000000, or clear both.",
        );
    }
    if days.len() != plan.weekdays.len()
        || !days.iter().all(|c| matches!(c, '1'..='7'))
        || !(1..=days.len() as i16).contains(&plan.target)
        || plan.routine.chars().count() > 60
        || !(0..=999).contains(&plan.position)
    {
        return json_error(
            StatusCode::BAD_REQUEST,
            "Use distinct weekdays from 1 to 7 and a target within the selected days.",
        );
    }
    match sqlx::query("UPDATE habits SET weekdays=$3,routine=$4,sort_order=$5,target_per_week=$6,quantity_target=$7,unit=$8,prompt_at=$9 WHERE user_id=$1 AND id=$2 AND active")
 .bind(id).bind(habit).bind(days.into_iter().collect::<String>()).bind(plan.routine.trim()).bind(plan.position).bind(plan.target).bind(plan.quantity_target).bind(plan.unit.as_deref().map(str::trim)).bind(plan.prompt_at).execute(pool).await{
 Ok(res) if res.rows_affected()==1=>Json(json!({"ok":true})).into_response(),
 Ok(_)=>json_error(StatusCode::NOT_FOUND,"Habit unavailable."),
 Err(_)=>json_error(StatusCode::SERVICE_UNAVAILABLE,"Could not save routine.")
 }
}

pub async fn journal_history(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<DateQuery>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, owner) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let Some(day) = q.date else {
        return json_error(StatusCode::BAD_REQUEST, "Select a date.");
    };
    match sqlx::query_scalar::<_,sqlx::types::Json<yearcraft_shared::JournalEntry>>("SELECT to_jsonb(j) FROM journal_versions j WHERE user_id=$1 AND entry_date=$2 ORDER BY updated_at DESC LIMIT 10").bind(owner).bind(day).fetch_all(pool).await{
 Ok(rows)=>([("Cache-Control","private, no-store")],Json(rows)).into_response(),
 Err(_)=>json_error(StatusCode::SERVICE_UNAVAILABLE,"Could not load earlier versions.")
 }
}

pub async fn link_vision(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(card): Path<Uuid>,
    Json(link): Json<yearcraft_shared::VisionLink>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match sqlx::query("UPDATE vision_board_items SET goal_id=$3 WHERE user_id=$1 AND id=$2 AND goal_id IS NOT DISTINCT FROM $4::uuid
 AND ($3::uuid IS NULL OR EXISTS(SELECT FROM goals WHERE user_id=$1 AND id=$3))")
 .bind(id).bind(card).bind(link.goal).bind(link.previous).execute(pool).await{
 Ok(r) if r.rows_affected()==1=>Json(json!({"ok":true})).into_response(),
 Ok(_)=>json_error(StatusCode::CONFLICT,"The card or goal is unavailable or changed. Reload to check."),
 Err(_)=>json_error(StatusCode::SERVICE_UNAVAILABLE,"Could not save goal link.")
 }
}

pub async fn study_queue(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match crate::study::queue(pool, id).await {
        Ok(data) => Json(data).into_response(),
        Err(_) => json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Could not load study tasks.",
        ),
    }
}
pub async fn change_study(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<yearcraft_shared::study::StudyChange>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, id) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match crate::study::change(pool, id, input).await {
        Ok(()) => Json(json!({"ok":true})).into_response(),
        Err(sqlx::Error::RowNotFound) => json_error(
            StatusCode::CONFLICT,
            "Check the stage, dates, links and task completion. Reload if this record changed.",
        ),
        Err(_) => json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Could not save this study plan.",
        ),
    }
}

#[derive(serde::Deserialize)]
#[serde(untagged)]
pub enum CalendarFile {
    Local(String),
    Zoned { file: String, zone: String },
}
pub async fn import_calendar(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<CalendarFile>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, owner) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let (raw, zone) = match input {
        CalendarFile::Local(file) => (file, String::new()),
        CalendarFile::Zoned { file, zone } => (file, zone),
    };
    let events = match yearcraft_shared::calendar_import::parse_in(&raw, &zone) {
        Ok(rows) => rows,
        Err(msg) => return json_error(StatusCode::BAD_REQUEST, msg),
    };
    match crate::ical::save(pool, owner, events).await {
        Ok(n) => Json(n).into_response(),
        Err(_) => json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Import could not be confirmed. Retry the same file safely.",
        ),
    }
}

pub async fn notes(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, owner) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let Ok((goals, projects)) = tokio::try_join!(
        sqlx::query_as("SELECT id,title FROM goals WHERE user_id=$1 ORDER BY title")
            .bind(owner)
            .fetch_all(pool),
        sqlx::query_as("SELECT id,name FROM projects WHERE user_id=$1 ORDER BY name")
            .bind(owner)
            .fetch_all(pool)
    ) else {
        return json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Unable to load note links.",
        );
    };
    match note_rows(pool, owner, "", None, None).await {
        Ok(rows) => {
            use sha2::{Digest, Sha256};
            let Some(token) = headers
                .get(header::COOKIE)
                .and_then(|h| h.to_str().ok())
                .and_then(extract_session_token)
            else {
                return json_error(StatusCode::UNAUTHORIZED, "Sign in again.");
            };
            // Distinct from both the random session token and its database lookup hash.
            let key: [u8; 32] = Sha256::new()
                .chain_update(b"yearcraft/note-draft/v1/")
                .chain_update(token.as_bytes())
                .finalize()
                .into();
            (
                [("cache-control", "private, no-store")],
                Json(yearcraft_shared::Notebook {
                    owner,
                    key: Some(key),
                    notes: rows,
                    goals,
                    projects,
                }),
            )
                .into_response()
        }
        Err(_) => json_error(StatusCode::SERVICE_UNAVAILABLE, "Unable to load notes."),
    }
}
pub async fn save_note(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json((expected, n)): Json<(Uuid, yearcraft_shared::Note)>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, owner) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    if owner != expected {
        return json_error(
            StatusCode::CONFLICT,
            "Your account changed. Sign back in before saving.",
        );
    }
    if n.title.trim().is_empty()
        || n.title.chars().count() > 160
        || n.collection.chars().count() > 60
        || n.body.chars().count() > 20000
        || n.revision < 0
    {
        return json_error(
            StatusCode::BAD_REQUEST,
            "Provide a title up to 160 characters, collection up to 60 and note up to 20,000.",
        );
    }
    let sql = if n.revision == 0 {
        "INSERT INTO private_notes(user_id,id,title,body,collection,pinned,favorite,archived,revision,goal_id,project_id) SELECT $1,$2,$3,$4,$5,$6,$7,$8,$9::bigint+1,$10,$11 WHERE ($10::uuid IS NULL OR EXISTS(SELECT FROM goals WHERE user_id=$1 AND id=$10)) AND ($11::uuid IS NULL OR EXISTS(SELECT FROM projects WHERE user_id=$1 AND id=$11)) ON CONFLICT DO NOTHING RETURNING revision"
    } else {
        "UPDATE private_notes SET title=$3,body=$4,collection=$5,pinned=$6,favorite=$7,archived=$8,goal_id=$10,project_id=$11,revision=revision+1,updated_at=now() WHERE user_id=$1 AND id=$2 AND revision=$9 AND ($10::uuid IS NULL OR EXISTS(SELECT FROM goals WHERE user_id=$1 AND id=$10)) AND ($11::uuid IS NULL OR EXISTS(SELECT FROM projects WHERE user_id=$1 AND id=$11)) RETURNING revision"
    };
    match sqlx::query_scalar::<_, i64>(sql)
        .bind(owner)
        .bind(n.id)
        .bind(n.title.trim())
        .bind(&n.body)
        .bind(n.collection.trim())
        .bind(n.pinned)
        .bind(n.favorite)
        .bind(n.archived)
        .bind(n.revision)
        .bind(n.goal_id)
        .bind(n.project_id)
        .fetch_optional(pool)
        .await
    {
        Ok(Some(revision)) => Json(revision).into_response(),
        Ok(None) => {
            let current = sqlx::query_scalar::<_, sqlx::types::Json<yearcraft_shared::Note>>(
                "SELECT to_jsonb(n) FROM private_notes n WHERE user_id=$1 AND id=$2",
            )
            .bind(owner)
            .bind(n.id)
            .fetch_optional(pool)
            .await;
            match current {
                Ok(Some(row))
                    if n.revision.checked_add(1) == Some(row.revision)
                        && row.title == n.title.trim()
                        && row.body == n.body
                        && row.collection == n.collection.trim()
                        && row.pinned == n.pinned
                        && row.favorite == n.favorite
                        && row.goal_id==n.goal_id && row.project_id==n.project_id && row.archived == n.archived =>
                {
                    Json(row.revision).into_response()
                }
                Err(_) => json_error(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "Unable to verify this save. Retry later.",
                ),
                _ => json_error(
                    StatusCode::CONFLICT,
                    "The saved note or its links changed. Check links, save a separate copy or discard edits.",
                ),
            }
        }
        Err(_) => json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Could not confirm save. Check the saved version before retrying.",
        ),
    }
}

pub async fn configure_home(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(mut hidden): Json<Vec<String>>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, owner) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let names = yearcraft_shared::HOME_SECTIONS;
    if hidden.len() > names.len() || hidden.iter().any(|s| !names.contains(&s.as_str())) {
        return json_error(
            StatusCode::BAD_REQUEST,
            "Choose only available Home sections.",
        );
    }
    hidden.sort();
    hidden.dedup();
    match sqlx::query("UPDATE user_preferences SET hidden_home=$2,onboarding_completed=true,updated_at=now() WHERE user_id=$1 RETURNING user_id").bind(owner).bind(hidden).fetch_one(pool).await{
 Ok(_)=>Json(json!({"ok":true})).into_response(),
 Err(_)=>json_error(StatusCode::SERVICE_UNAVAILABLE,"Home settings could not be saved.")
 }
}

async fn note_rows(
    pool: &sqlx::PgPool,
    owner: Uuid,
    term: &str,
    after: Option<Uuid>,
    filter: Option<&str>,
) -> Result<Vec<yearcraft_shared::Note>, sqlx::Error> {
    Ok(sqlx::query_scalar::<_,sqlx::types::Json<yearcraft_shared::Note>>("SELECT to_jsonb(n)-'user_id' FROM private_notes n
 WHERE n.user_id=$1 AND ($2::uuid IS NULL OR (n.pinned,n.updated_at,n.id)<(SELECT pinned,updated_at,id FROM private_notes WHERE user_id=$1 AND id=$2))
 AND ($3='' OR strpos(lower(n.title),lower($3))>0 OR strpos(lower(n.collection),lower($3))>0 OR strpos(lower(n.body),lower($3))>0)
 AND ($4::text IS NULL OR (n.archived=($4='Archive') AND ($4<>'Favorites' OR n.favorite)))
 ORDER BY n.pinned DESC,n.updated_at DESC,n.id DESC LIMIT 25")
 .bind(owner).bind(after).bind(term).bind(filter).fetch_all(pool).await?.into_iter().map(|r|r.0).collect())
}
pub async fn note_page(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json((expected, term, after, filter)): Json<(Uuid, String, Option<Uuid>, String)>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, owner) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    if expected != owner
        || term.chars().count() > 200
        || !matches!(filter.as_str(), "Active" | "Archive" | "Favorites")
    {
        return json_error(
            StatusCode::BAD_REQUEST,
            "Reload notes and check your search.",
        );
    }
    match note_rows(pool, owner, term.trim(), after, Some(&filter)).await {
        Ok(rows) => ([("cache-control", "private, no-store")], Json(rows)).into_response(),
        Err(_) => json_error(StatusCode::SERVICE_UNAVAILABLE, "Unable to load notes."),
    }
}
pub async fn note_history(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, owner) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match sqlx::query_scalar::<_,sqlx::types::Json<yearcraft_shared::Note>>("SELECT previous FROM private_note_history WHERE user_id=$1 AND note_id=$2 ORDER BY revision DESC LIMIT 10").bind(owner).bind(id).fetch_all(pool).await{
 Ok(rows)=>([("cache-control","private, no-store")],Json(rows)).into_response(),
 Err(_)=>json_error(StatusCode::SERVICE_UNAVAILABLE,"Unable to load note history.")
 }
}

pub async fn occasion(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(plan): Json<yearcraft_shared::occasions::Occasion>,
) -> Response {
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, owner) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    if plan.owner != owner {
        return json_error(StatusCode::CONFLICT, "Account changed. Reload first.");
    }
    let dates = match plan.preview() {
        Ok(v) => v,
        Err(e) => return json_error(StatusCode::BAD_REQUEST, e),
    };
    let result=async{
 let mut tx=pool.begin().await?;
 for (i,(date,due)) in dates.into_iter().enumerate(){
 let title=format!("{} · {}",plan.kind,plan.title.trim());
 let event=sqlx::query_scalar::<_,Uuid>("INSERT INTO calendar_events(user_id,title,event_date,category,all_day,import_uid)
 VALUES($1,$2,$3,'reminder',true,$4) ON CONFLICT DO NOTHING RETURNING id").bind(owner).bind(&title).bind(date).bind(format!("urn:yearcraft:occasion:{}:{i}",plan.id)).fetch_one(&mut *tx).await?;
 if plan.lead>0||!plan.checklist.is_empty(){
 let parent=sqlx::query_scalar::<_,Uuid>("INSERT INTO tasks(user_id,title,category,due_date) VALUES($1,$2,$3,$4) RETURNING id").bind(owner).bind(format!("Prepare · {title}")).bind(&plan.kind).bind(due).fetch_one(&mut *tx).await?;
 sqlx::query("UPDATE calendar_events SET task_id=$3 WHERE user_id=$1 AND id=$2").bind(owner).bind(event).bind(parent).execute(&mut *tx).await?;
 sqlx::query("INSERT INTO tasks(user_id,title,category,due_date,parent_id) SELECT $1,item,$2,$3,$4 FROM unnest($5::text[]) item").bind(owner).bind(&plan.kind).bind(due).bind(parent).bind(&plan.checklist).execute(&mut *tx).await?;
 }
 }
 tx.commit().await
 }.await;
    match result {
        Ok(()) => Json(true).into_response(),
        Err(sqlx::Error::RowNotFound) => json_error(
            StatusCode::CONFLICT,
            "This plan already exists. Check Calendar before adding another.",
        ),
        Err(_) => json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Could not confirm the plan. Check Calendar or retry.",
        ),
    }
}

pub async fn move_event(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json((before, after)): Json<(chrono::NaiveDate, chrono::NaiveDate)>,
) -> Response {
    use chrono::Datelike;
    let pool = match require_pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (_, owner) = match require_user(&headers, pool).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    if before == after || !(1..=9999).contains(&after.year()) {
        return json_error(StatusCode::BAD_REQUEST, "Choose a different calendar date.");
    }
    match sqlx::query("UPDATE calendar_events SET event_date=$4,updated_at=now() WHERE user_id=$1 AND id=$2 AND event_date=$3 RETURNING id").bind(owner).bind(id).bind(before).bind(after).fetch_optional(pool).await{
 Ok(Some(_))=>Json(true).into_response(),
 Ok(None)=>json_error(StatusCode::CONFLICT,"Event changed or unavailable. Reload your calendar."),
 Err(_)=>json_error(StatusCode::SERVICE_UNAVAILABLE,"Could not confirm this move. Reload to check.")
 }
}
