//! Database connection pooling, migrations, and user-isolated PostgreSQL repositories for YearCraft.

use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use sqlx::postgres::PgPoolOptions;
use sqlx::{PgPool, Row};
use uuid::Uuid;
use yearcraft_shared::{
    DailyMood, FinancialTransaction, GoalItem, GoalMilestone, JournalEntry, MoodLevel, SavingsGoal,
    SessionInfo, TaskItem, UserPreferences, UserPublic, WorkoutItem,
};

/// Create a PostgreSQL connection pool with sensible production defaults.
pub async fn create_pool(database_url: &str, max_connections: u32) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(max_connections)
        .connect(database_url)
        .await
}

/// Execute version-controlled SQLx migrations embedded from `../../migrations`.
pub async fn run_migrations(pool: &PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!("../../migrations").run(pool).await
}

/// Create a new user account and initialize empty default preferences in a transaction.
pub async fn create_user_with_preferences(
    pool: &PgPool,
    email: &str,
    password_hash: &str,
    display_name: &str,
) -> Result<UserPublic, sqlx::Error> {
    let mut tx = pool.begin().await?;

    let row = sqlx::query(
        r#"
        INSERT INTO users (email, password_hash)
        VALUES ($1, $2)
        RETURNING id, email, created_at
        "#,
    )
    .bind(email)
    .bind(password_hash)
    .fetch_one(&mut *tx)
    .await?;

    let user_id: Uuid = row.get("id");
    let email: String = row.get("email");
    let created_at: DateTime<Utc> = row.get("created_at");

    sqlx::query(
        r#"
        INSERT INTO user_preferences (user_id, display_name)
        VALUES ($1, $2)
        "#,
    )
    .bind(user_id)
    .bind(display_name)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(UserPublic {
        id: user_id,
        email,
        created_at,
    })
}

/// Look up a user's ID and password hash by email (case-insensitive).
pub async fn find_user_credentials_by_email(
    pool: &PgPool,
    email: &str,
) -> Result<Option<(Uuid, String)>, sqlx::Error> {
    let row = sqlx::query(
        r#"
        SELECT id, password_hash
        FROM users
        WHERE LOWER(email) = LOWER($1)
        "#,
    )
    .bind(email)
    .fetch_optional(pool)
    .await?;

    Ok(row.map(|r| (r.get("id"), r.get("password_hash"))))
}

/// Delete a user account (cascades to all owned data).
pub async fn delete_user(pool: &PgPool, user_id: Uuid) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

/// Store a new hashed session token.
pub async fn create_session(
    pool: &PgPool,
    user_id: Uuid,
    token_hash: &str,
    user_agent: Option<&str>,
    ip_hint: Option<&str>,
    expires_at: DateTime<Utc>,
) -> Result<Uuid, sqlx::Error> {
    let row = sqlx::query(
        r#"
        INSERT INTO sessions (user_id, token_hash, user_agent, ip_hint, expires_at)
        VALUES ($1, $2, $3, $4, $5)
        RETURNING id
        "#,
    )
    .bind(user_id)
    .bind(token_hash)
    .bind(user_agent)
    .bind(ip_hint)
    .bind(expires_at)
    .fetch_one(pool)
    .await?;
    Ok(row.get("id"))
}

/// Resolve an unexpired session by its hashed token and bump `last_seen_at`.
pub async fn resolve_session(
    pool: &PgPool,
    token_hash: &str,
) -> Result<Option<(Uuid, Uuid)>, sqlx::Error> {
    let row = sqlx::query(
        r#"
        UPDATE sessions
        SET last_seen_at = NOW()
        WHERE token_hash = $1 AND expires_at > NOW()
        RETURNING id, user_id
        "#,
    )
    .bind(token_hash)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|r| (r.get("id"), r.get("user_id"))))
}

/// Revoke a session by token hash.
pub async fn revoke_session_by_hash(pool: &PgPool, token_hash: &str) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
        .bind(token_hash)
        .execute(pool)
        .await?;
    Ok(())
}

/// Revoke a specific session owned by `user_id`.
pub async fn revoke_user_session(
    pool: &PgPool,
    user_id: Uuid,
    session_id: Uuid,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM sessions WHERE id = $1 AND user_id = $2")
        .bind(session_id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

/// List active sessions for a user (never returns token hashes).
pub async fn list_user_sessions(
    pool: &PgPool,
    user_id: Uuid,
    current_session_id: Option<Uuid>,
) -> Result<Vec<SessionInfo>, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT id, user_agent, ip_hint, expires_at, last_seen_at
        FROM sessions
        WHERE user_id = $1 AND expires_at > NOW()
        ORDER BY last_seen_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| {
            let id: Uuid = r.get("id");
            SessionInfo {
                id,
                user_agent: r.get("user_agent"),
                ip_hint: r.get("ip_hint"),
                expires_at: r.get("expires_at"),
                last_seen_at: r.get("last_seen_at"),
                is_current: current_session_id == Some(id),
            }
        })
        .collect())
}

/// Fetch user preferences.
pub async fn get_preferences(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Option<UserPreferences>, sqlx::Error> {
    let row = sqlx::query(
        r#"
        SELECT user_id, display_name, year_word, primary_color, secondary_color,
               theme_mode, scene_preference, reduced_motion, timezone,
               onboarding_completed, notifications_enabled
        FROM user_preferences
        WHERE user_id = $1
        "#,
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?;

    Ok(row.map(|r| UserPreferences {
        user_id: r.get("user_id"),
        display_name: r.get("display_name"),
        year_word: r.get("year_word"),
        primary_color: r.get("primary_color"),
        secondary_color: r.get("secondary_color"),
        theme_mode: r.get("theme_mode"),
        scene_preference: r.get("scene_preference"),
        reduced_motion: r.get("reduced_motion"),
        timezone: r.get("timezone"),
        onboarding_completed: r.get("onboarding_completed"),
        notifications_enabled: r.get("notifications_enabled"),
    }))
}

/// List tasks owned by `user_id`.
pub async fn list_tasks(
    pool: &PgPool,
    user_id: Uuid,
    due_date: Option<NaiveDate>,
) -> Result<Vec<TaskItem>, sqlx::Error> {
    let rows = match due_date {
        Some(date) => {
            sqlx::query(
                r#"
                SELECT id, user_id, title, notes, completed, priority, due_date,
                       completed_at, sort_order, created_at
                FROM tasks
                WHERE user_id = $1 AND due_date = $2
                ORDER BY completed ASC, sort_order ASC, created_at DESC
                "#,
            )
            .bind(user_id)
            .bind(date)
            .fetch_all(pool)
            .await?
        }
        None => {
            sqlx::query(
                r#"
                SELECT id, user_id, title, notes, completed, priority, due_date,
                       completed_at, sort_order, created_at
                FROM tasks
                WHERE user_id = $1
                ORDER BY completed ASC, due_date ASC NULLS LAST, created_at DESC
                "#,
            )
            .bind(user_id)
            .fetch_all(pool)
            .await?
        }
    };

    Ok(rows
        .into_iter()
        .map(|r| TaskItem {
            id: r.get("id"),
            user_id: r.get("user_id"),
            title: r.get("title"),
            notes: r.get("notes"),
            completed: r.get("completed"),
            priority: r.get("priority"),
            due_date: r.get("due_date"),
            completed_at: r.get("completed_at"),
            sort_order: r.get("sort_order"),
            created_at: r.get("created_at"),
        })
        .collect())
}

/// Create a task strictly owned by `user_id`.
pub async fn create_task(
    pool: &PgPool,
    user_id: Uuid,
    title: &str,
    notes: Option<&str>,
    priority: i16,
    due_date: Option<NaiveDate>,
) -> Result<TaskItem, sqlx::Error> {
    let r = sqlx::query(
        r#"
        INSERT INTO tasks (user_id, title, notes, priority, due_date)
        VALUES ($1, $2, $3, $4, $5)
        RETURNING id, user_id, title, notes, completed, priority, due_date,
                  completed_at, sort_order, created_at
        "#,
    )
    .bind(user_id)
    .bind(title)
    .bind(notes)
    .bind(priority.clamp(0, 2))
    .bind(due_date)
    .fetch_one(pool)
    .await?;

    Ok(TaskItem {
        id: r.get("id"),
        user_id: r.get("user_id"),
        title: r.get("title"),
        notes: r.get("notes"),
        completed: r.get("completed"),
        priority: r.get("priority"),
        due_date: r.get("due_date"),
        completed_at: r.get("completed_at"),
        sort_order: r.get("sort_order"),
        created_at: r.get("created_at"),
    })
}

/// Delete a task scoped by `user_id` (prevents IDOR).
pub async fn delete_task(pool: &PgPool, user_id: Uuid, task_id: Uuid) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM tasks WHERE id = $1 AND user_id = $2")
        .bind(task_id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

/// Upsert a daily mood entry scoped by `user_id`.
pub async fn upsert_mood(
    pool: &PgPool,
    user_id: Uuid,
    logged_on: NaiveDate,
    mood: MoodLevel,
    note: Option<&str>,
) -> Result<DailyMood, sqlx::Error> {
    let r = sqlx::query(
        r#"
        INSERT INTO daily_moods (user_id, logged_on, mood, note)
        VALUES ($1, $2, $3, $4)
        ON CONFLICT (user_id, logged_on)
        DO UPDATE SET mood = EXCLUDED.mood, note = EXCLUDED.note, updated_at = NOW()
        RETURNING id, user_id, logged_on, mood, note
        "#,
    )
    .bind(user_id)
    .bind(logged_on)
    .bind(mood.as_str())
    .bind(note)
    .fetch_one(pool)
    .await?;

    let mood_str: String = r.get("mood");
    Ok(DailyMood {
        id: r.get("id"),
        user_id: r.get("user_id"),
        logged_on: r.get("logged_on"),
        mood: MoodLevel::parse(&mood_str).unwrap_or(MoodLevel::Okay),
        note: r.get("note"),
    })
}

/// Upsert a journal entry scoped by `user_id`.
pub async fn upsert_journal(
    pool: &PgPool,
    user_id: Uuid,
    entry_date: NaiveDate,
    title: &str,
    content: &str,
) -> Result<JournalEntry, sqlx::Error> {
    let r = sqlx::query(
        r#"
        INSERT INTO journal_entries (user_id, entry_date, title, content)
        VALUES ($1, $2, $3, $4)
        ON CONFLICT (user_id, entry_date)
        DO UPDATE SET title = EXCLUDED.title, content = EXCLUDED.content, updated_at = NOW()
        RETURNING id, user_id, entry_date, title, content, updated_at
        "#,
    )
    .bind(user_id)
    .bind(entry_date)
    .bind(title)
    .bind(content)
    .fetch_one(pool)
    .await?;

    Ok(JournalEntry {
        id: r.get("id"),
        user_id: r.get("user_id"),
        entry_date: r.get("entry_date"),
        title: r.get("title"),
        content: r.get("content"),
        updated_at: r.get("updated_at"),
    })
}

/// List goals with milestones for `user_id`.
pub async fn list_goals(pool: &PgPool, user_id: Uuid) -> Result<Vec<GoalItem>, sqlx::Error> {
    let goal_rows = sqlx::query(
        r#"
        SELECT id, user_id, title, description, category, progress, is_primary,
               target_date, completed_at
        FROM goals
        WHERE user_id = $1
        ORDER BY is_primary DESC, sort_order ASC, created_at ASC
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;

    let milestone_rows = sqlx::query(
        r#"
        SELECT id, goal_id, title, completed, sort_order
        FROM goal_milestones
        WHERE user_id = $1
        ORDER BY sort_order ASC, created_at ASC
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;

    let mut milestones: Vec<GoalMilestone> = milestone_rows
        .into_iter()
        .map(|m| GoalMilestone {
            id: m.get("id"),
            goal_id: m.get("goal_id"),
            title: m.get("title"),
            completed: m.get("completed"),
            sort_order: m.get("sort_order"),
        })
        .collect();

    Ok(goal_rows
        .into_iter()
        .map(|g| {
            let gid: Uuid = g.get("id");
            let mut own = Vec::new();
            let mut i = 0;
            while i < milestones.len() {
                if milestones[i].goal_id == gid {
                    own.push(milestones.remove(i));
                } else {
                    i += 1;
                }
            }
            GoalItem {
                id: gid,
                user_id: g.get("user_id"),
                title: g.get("title"),
                description: g.get("description"),
                category: g.get("category"),
                progress: g.get("progress"),
                is_primary: g.get("is_primary"),
                target_date: g.get("target_date"),
                completed_at: g.get("completed_at"),
                milestones: own,
            }
        })
        .collect())
}

/// Update goal progress (0..=100) scoped by `user_id`.
pub async fn update_goal_progress(
    pool: &PgPool,
    user_id: Uuid,
    goal_id: Uuid,
    progress: i16,
) -> Result<bool, sqlx::Error> {
    let clamped = progress.clamp(0, 100);
    let res = sqlx::query(
        r#"
        UPDATE goals
        SET progress = $3,
            completed_at = CASE WHEN $3 = 100 THEN COALESCE(completed_at, NOW()) ELSE NULL END,
            updated_at = NOW()
        WHERE id = $1 AND user_id = $2
        "#,
    )
    .bind(goal_id)
    .bind(user_id)
    .bind(clamped)
    .execute(pool)
    .await?;
    Ok(res.rows_affected() > 0)
}

/// List financial transactions scoped by `user_id`.
pub async fn list_transactions(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Vec<FinancialTransaction>, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT id, user_id, amount, category, is_income, description, occurred_on
        FROM transactions
        WHERE user_id = $1
        ORDER BY occurred_on DESC, created_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| FinancialTransaction {
            id: r.get("id"),
            user_id: r.get("user_id"),
            amount: r.get("amount"),
            category: r.get("category"),
            is_income: r.get("is_income"),
            description: r.get("description"),
            occurred_on: r.get("occurred_on"),
        })
        .collect())
}

/// Create a financial transaction using exact `Decimal` amount.
pub async fn create_transaction(
    pool: &PgPool,
    user_id: Uuid,
    amount: Decimal,
    category: &str,
    is_income: bool,
    description: Option<&str>,
    occurred_on: NaiveDate,
) -> Result<FinancialTransaction, sqlx::Error> {
    let r = sqlx::query(
        r#"
        INSERT INTO transactions (user_id, amount, category, is_income, description, occurred_on)
        VALUES ($1, $2, $3, $4, $5, $6)
        RETURNING id, user_id, amount, category, is_income, description, occurred_on
        "#,
    )
    .bind(user_id)
    .bind(amount)
    .bind(category)
    .bind(is_income)
    .bind(description)
    .bind(occurred_on)
    .fetch_one(pool)
    .await?;

    Ok(FinancialTransaction {
        id: r.get("id"),
        user_id: r.get("user_id"),
        amount: r.get("amount"),
        category: r.get("category"),
        is_income: r.get("is_income"),
        description: r.get("description"),
        occurred_on: r.get("occurred_on"),
    })
}

/// List savings goals for `user_id`.
pub async fn list_savings_goals(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Vec<SavingsGoal>, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT id, user_id, title, target_amount, current_amount, target_date
        FROM savings_goals
        WHERE user_id = $1
        ORDER BY created_at ASC
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| SavingsGoal {
            id: r.get("id"),
            user_id: r.get("user_id"),
            title: r.get("title"),
            target_amount: r.get("target_amount"),
            current_amount: r.get("current_amount"),
            target_date: r.get("target_date"),
        })
        .collect())
}

/// List workouts for `user_id`.
pub async fn list_workouts(pool: &PgPool, user_id: Uuid) -> Result<Vec<WorkoutItem>, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT id, user_id, logged_on, workout_type, duration_minutes, calories, notes
        FROM workouts
        WHERE user_id = $1
        ORDER BY logged_on DESC, created_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| WorkoutItem {
            id: r.get("id"),
            user_id: r.get("user_id"),
            logged_on: r.get("logged_on"),
            workout_type: r.get("workout_type"),
            duration_minutes: r.get("duration_minutes"),
            calories: r.get("calories"),
            notes: r.get("notes"),
        })
        .collect())
}
