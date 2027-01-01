//! Database connection pooling, migrations, and user-isolated PostgreSQL repositories for YearCraft.

use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use sqlx::postgres::PgPoolOptions;
use sqlx::{PgPool, Row};
use uuid::Uuid;
use yearcraft_shared::{
    CalendarEvent, ContentItem, DailyMood, FinancialTransaction, GoalItem, GoalMilestone,
    HealthLog, JournalEntry, MonthlyReset, MoodLevel, SavingsGoal, SessionInfo, TaskItem,
    UserPreferences, UserPublic, VisionBoardItem, WorkoutItem,
};

/// Create a PostgreSQL connection pool tuned for low-latency serverless Neon connections.
pub async fn create_pool(database_url: &str, max_connections: u32) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(max_connections)
        .min_connections(1)
        .acquire_timeout(std::time::Duration::from_secs(10))
        .idle_timeout(std::time::Duration::from_secs(120))
        .max_lifetime(std::time::Duration::from_secs(900))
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
    create_account(pool, email, password_hash, Some(display_name)).await
}

pub async fn create_account(
    pool: &PgPool,
    email: &str,
    password_hash: &str,
    display_name: Option<&str>,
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

    if let Some(display_name) = display_name {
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
    }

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
               onboarding_completed, notifications_enabled, hidden_home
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
        hidden_home: r.get("hidden_home"),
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
                       completed_at, sort_order, created_at, recurrence, parent_id, category, tags,
                (SELECT coalesce(sum(f.actual_minutes),0)::bigint FROM focus_sessions f
                 WHERE f.user_id=$1 AND f.task_id=tasks.id AND f.mode<>'break' AND f.actual_minutes>0
                   AND f.ended_at BETWEEN f.started_at AND now()) AS focus_minutes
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
                       completed_at, sort_order, created_at, recurrence, parent_id, category, tags,
                (SELECT coalesce(sum(f.actual_minutes),0)::bigint FROM focus_sessions f
                 WHERE f.user_id=$1 AND f.task_id=tasks.id AND f.mode<>'break' AND f.actual_minutes>0
                   AND f.ended_at BETWEEN f.started_at AND now()) AS focus_minutes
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
            recurrence: r.get("recurrence"),
            parent_id: r.get("parent_id"),
            category: r.get("category"),
            tags: r.get("tags"),
            focus_minutes: r.get("focus_minutes"),
            sort_order: r.get("sort_order"),
            created_at: r.get("created_at"),
        })
        .collect())
}

/// Create a task strictly owned by `user_id`.
pub async fn create_task(
    pool: &PgPool,
    recurrence: Option<&str>,
    user_id: Uuid,
    title: &str,
    notes: Option<&str>,
    priority: i16,
    due_date: Option<NaiveDate>,
) -> Result<TaskItem, sqlx::Error> {
    let r = sqlx::query(
        r#"
        INSERT INTO tasks (user_id, title, notes, priority, due_date, recurrence)
        VALUES ($1, $2, $3, $4, $5, $6)
        RETURNING id, user_id, title, notes, completed, priority, due_date,
                  completed_at, sort_order, created_at, recurrence, parent_id, category, tags, 0::bigint AS focus_minutes
        "#,
    )
    .bind(user_id)
    .bind(title)
    .bind(notes)
    .bind(priority.clamp(0, 2))
    .bind(due_date)
    .bind(recurrence)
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
        recurrence: r.get("recurrence"),
        parent_id: r.get("parent_id"),
        category: r.get("category"),
        tags: r.get("tags"),
        focus_minutes: r.get("focus_minutes"),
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
        DO UPDATE SET mood = EXCLUDED.mood, note = COALESCE(EXCLUDED.note, daily_moods.note), updated_at = NOW()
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
    previous: Option<DateTime<Utc>>,
) -> Result<JournalEntry, sqlx::Error> {
    let r = sqlx::query(
        r#"
        INSERT INTO journal_entries AS j (user_id, entry_date, title, content)
        SELECT $1,$2,$3,$4 WHERE $5::timestamptz IS NULL OR EXISTS (
            SELECT FROM journal_entries WHERE user_id=$1 AND entry_date=$2 AND updated_at=$5)
        ON CONFLICT (user_id, entry_date)
        DO UPDATE SET title = EXCLUDED.title, content = EXCLUDED.content,
            updated_at = greatest(clock_timestamp(),j.updated_at + interval '1 microsecond')
        WHERE j.updated_at=$5
        RETURNING id, user_id, entry_date, title, content, updated_at
        "#,
    )
    .bind(user_id)
    .bind(entry_date)
    .bind(title)
    .bind(content)
    .bind(previous)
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
        SELECT id, goal_id, title, completed, sort_order, completed_at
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
            completed_at: m.get("completed_at"),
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

/// Create a habit owned by `user_id`.
pub async fn create_habit(
    pool: &PgPool,
    user_id: Uuid,
    name: &str,
    icon: &str,
    color: &str,
    target_per_week: i16,
) -> Result<Uuid, sqlx::Error> {
    let row = sqlx::query(
        r#"
        INSERT INTO habits (user_id, name, icon, color, target_per_week)
        VALUES ($1, $2, $3, $4, $5)
        RETURNING id
        "#,
    )
    .bind(user_id)
    .bind(name)
    .bind(icon)
    .bind(color)
    .bind(target_per_week.clamp(1, 7))
    .fetch_one(pool)
    .await?;
    Ok(row.get("id"))
}

/// Toggle a habit log entry scoped strictly to a habit owned by `user_id`.
pub async fn toggle_habit_log(
    pool: &PgPool,
    user_id: Uuid,
    habit_id: Uuid,
    logged_on: NaiveDate,
    completed: bool,
    skipped: bool,
) -> Result<bool, sqlx::Error> {
    let row=sqlx::query("INSERT INTO habit_logs (user_id,habit_id,logged_on,completed,skipped)
 SELECT $1,$2,$3,$4,$5 FROM habits WHERE user_id=$1 AND id=$2 AND active AND (quantity_target IS NULL OR NOT $4) FOR SHARE
 ON CONFLICT(habit_id,logged_on) DO UPDATE SET completed=EXCLUDED.completed,skipped=EXCLUDED.skipped
 WHERE habit_logs.user_id=$1 AND (habit_logs.quantity IS NULL OR habit_logs.quantity<habit_logs.quantity_target AND NOT $4)")
 .bind(user_id).bind(habit_id).bind(logged_on).bind(completed).bind(skipped).execute(pool).await?;
    Ok(row.rows_affected() == 1)
}

/// List mood logs for a calendar year (powers "Year in Dots").
pub async fn list_moods_for_year(
    pool: &PgPool,
    user_id: Uuid,
    year: i32,
) -> Result<Vec<DailyMood>, sqlx::Error> {
    let start = NaiveDate::from_ymd_opt(year, 1, 1).expect("valid start");
    let end = NaiveDate::from_ymd_opt(year, 12, 31).expect("valid end");
    let rows = sqlx::query(
        r#"
        SELECT id, user_id, logged_on, mood, note
        FROM daily_moods
        WHERE user_id = $1 AND logged_on BETWEEN $2 AND $3
        ORDER BY logged_on ASC
        "#,
    )
    .bind(user_id)
    .bind(start)
    .bind(end)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| {
            let mood_str: String = r.get("mood");
            DailyMood {
                id: r.get("id"),
                user_id: r.get("user_id"),
                logged_on: r.get("logged_on"),
                mood: MoodLevel::parse(&mood_str).unwrap_or(MoodLevel::Okay),
                note: r.get("note"),
            }
        })
        .collect())
}

/// Create a calendar event owned by `user_id`.
pub async fn create_calendar_event(
    pool: &PgPool,
    user_id: Uuid,
    title: &str,
    event_date: NaiveDate,
    category: &str,
    times: Option<(chrono::NaiveTime, Option<chrono::NaiveTime>)>,
    weeks: i32,
) -> Result<CalendarEvent, sqlx::Error> {
    let r = sqlx::query(
        r#"
        WITH added AS (INSERT INTO calendar_events (user_id,title,event_date,category,start_time,end_time,all_day)
        SELECT $1,$2,$3::date+7*n,$4,$5,$6,$5::time IS NULL FROM generate_series(0,$7::int-1) n
        RETURNING *) SELECT * FROM added ORDER BY event_date LIMIT 1
        "#,
    )
    .bind(user_id)
    .bind(title)
    .bind(event_date)
    .bind(category).bind(times.map(|t|t.0)).bind(times.and_then(|t|t.1)).bind(weeks)
    .fetch_one(pool)
    .await?;
    Ok(CalendarEvent {
        id: r.get("id"),
        user_id: r.get("user_id"),
        title: r.get("title"),
        description: r.get("description"),
        event_date: r.get("event_date"),
        start_time: r.get("start_time"),
        end_time: r.get("end_time"),
        category: r.get("category"),
        color: r.get("color"),
        all_day: r.get("all_day"),
    })
}

/// Upsert daily health log (water, sleep, steps).
pub async fn upsert_health_log(
    pool: &PgPool,
    user_id: Uuid,
    logged_on: NaiveDate,
    water_glasses: i16,
    sleep_hours: Option<Decimal>,
    steps: i32,
) -> Result<HealthLog, sqlx::Error> {
    let r = sqlx::query(
        r#"
        INSERT INTO health_logs (user_id, logged_on, water_glasses, sleep_hours, steps)
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT (user_id, logged_on)
        DO UPDATE SET water_glasses = EXCLUDED.water_glasses,
                      sleep_hours = EXCLUDED.sleep_hours,
                      steps = EXCLUDED.steps,
                      updated_at = NOW()
        RETURNING id, user_id, logged_on, water_glasses, sleep_hours, sleep_quality, steps, notes
        "#,
    )
    .bind(user_id)
    .bind(logged_on)
    .bind(water_glasses.clamp(0, 30))
    .bind(sleep_hours)
    .bind(steps.max(0))
    .fetch_one(pool)
    .await?;
    Ok(HealthLog {
        id: r.get("id"),
        user_id: r.get("user_id"),
        logged_on: r.get("logged_on"),
        water_glasses: r.get("water_glasses"),
        sleep_hours: r.get("sleep_hours"),
        sleep_quality: r.get("sleep_quality"),
        steps: r.get("steps"),
        notes: r.get("notes"),
    })
}

/// Create a goal owned by `user_id`.
pub async fn create_goal(
    pool: &PgPool,
    user_id: Uuid,
    title: &str,
    category: &str,
    is_primary: bool,
    target_date: Option<NaiveDate>,
) -> Result<Uuid, sqlx::Error> {
    let r = sqlx::query(
        r#"
        INSERT INTO goals (user_id, title, category, is_primary,target_date)
        VALUES ($1, $2, $3, $4,$5)
        RETURNING id
        "#,
    )
    .bind(user_id)
    .bind(title)
    .bind(category)
    .bind(is_primary)
    .bind(target_date)
    .fetch_one(pool)
    .await?;
    Ok(r.get("id"))
}

/// Create a savings goal owned by `user_id`.
pub async fn create_savings_goal(
    pool: &PgPool,
    user_id: Uuid,
    title: &str,
    target_amount: Decimal,
    current_amount: Decimal,
) -> Result<SavingsGoal, sqlx::Error> {
    let r = sqlx::query(
        r#"
        INSERT INTO savings_goals (user_id, title, target_amount, current_amount)
        VALUES ($1, $2, $3, $4)
        RETURNING id, user_id, title, target_amount, current_amount, target_date
        "#,
    )
    .bind(user_id)
    .bind(title)
    .bind(target_amount)
    .bind(current_amount)
    .fetch_one(pool)
    .await?;
    Ok(SavingsGoal {
        id: r.get("id"),
        user_id: r.get("user_id"),
        title: r.get("title"),
        target_amount: r.get("target_amount"),
        current_amount: r.get("current_amount"),
        target_date: r.get("target_date"),
    })
}

/// Create a content planning item owned by `user_id`.
pub async fn create_content_item(
    pool: &PgPool,
    user_id: Uuid,
    title: &str,
    platform: &str,
    status: &str,
) -> Result<ContentItem, sqlx::Error> {
    let r = sqlx::query(
        r#"
        INSERT INTO content_items (user_id, title, platform, status)
        VALUES ($1, $2, $3, $4)
        RETURNING id, user_id, title, body, platform, status, scheduled_date, notes
        "#,
    )
    .bind(user_id)
    .bind(title)
    .bind(platform)
    .bind(status)
    .fetch_one(pool)
    .await?;
    Ok(ContentItem {
        id: r.get("id"),
        user_id: r.get("user_id"),
        title: r.get("title"),
        body: r.get("body"),
        platform: r.get("platform"),
        status: r.get("status"),
        scheduled_date: r.get("scheduled_date"),
        notes: r.get("notes"),
    })
}

/// Create a vision board card owned by `user_id`.
pub async fn create_vision_item(
    pool: &PgPool,
    user_id: Uuid,
    title: &str,
    note: &str,
    goal_id: Option<Uuid>,
) -> Result<VisionBoardItem, sqlx::Error> {
    let r = sqlx::query(
        r#"
        INSERT INTO vision_board_items (user_id, title, note, goal_id)
        VALUES ($1, $2, $3, $4)
        RETURNING id, user_id, title, note, image_url, goal_id, pos_x, pos_y, width, height
        "#,
    )
    .bind(user_id)
    .bind(title)
    .bind(note)
    .bind(goal_id)
    .fetch_one(pool)
    .await?;
    Ok(VisionBoardItem {
        id: r.get("id"),
        user_id: r.get("user_id"),
        title: r.get("title"),
        note: r.get("note"),
        image_url: r.get("image_url"),
        goal_id: r.get("goal_id"),
        pos_x: r.get("pos_x"),
        pos_y: r.get("pos_y"),
        width: r.get("width"),
        height: r.get("height"),
    })
}

/// Upsert a monthly reset reflection owned by `user_id`.
pub async fn upsert_monthly_reset(
    pool: &PgPool,
    user_id: Uuid,
    month_year: &str,
    achievements: &str,
    lessons: &str,
    next_priorities: &str,
) -> Result<MonthlyReset, sqlx::Error> {
    let r = sqlx::query(
        r#"
        INSERT INTO monthly_resets (user_id, month_year, achievements, lessons, next_priorities)
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT (user_id, month_year)
        DO UPDATE SET achievements = EXCLUDED.achievements,
                      lessons = EXCLUDED.lessons,
                      next_priorities = EXCLUDED.next_priorities,
                      updated_at = NOW()
        RETURNING id, user_id, month_year, achievements, challenges, habit_reflection,
                  goal_reflection, financial_reflection, lessons, next_priorities, updated_at
        "#,
    )
    .bind(user_id)
    .bind(month_year)
    .bind(achievements)
    .bind(lessons)
    .bind(next_priorities)
    .fetch_one(pool)
    .await?;
    Ok(MonthlyReset {
        id: r.get("id"),
        user_id: r.get("user_id"),
        month_year: r.get("month_year"),
        achievements: r.get("achievements"),
        challenges: r.get("challenges"),
        habit_reflection: r.get("habit_reflection"),
        goal_reflection: r.get("goal_reflection"),
        financial_reflection: r.get("financial_reflection"),
        lessons: r.get("lessons"),
        next_priorities: r.get("next_priorities"),
        updated_at: r.get("updated_at"),
    })
}

/// Update user preferences scoped strictly by `user_id`.
#[allow(clippy::too_many_arguments)]
pub async fn update_preferences(
    pool: &PgPool,
    user_id: Uuid,
    display_name: &str,
    year_word: &str,
    primary_color: &str,
    secondary_color: &str,
    theme_mode: &str,
    scene_preference: &str,
    reduced_motion: bool,
    onboarding_completed: bool,
) -> Result<UserPreferences, sqlx::Error> {
    let r = sqlx::query(
        r#"
        UPDATE user_preferences
        SET display_name = $2,
            year_word = $3,
            primary_color = $4,
            secondary_color = $5,
            theme_mode = $6,
            scene_preference = $7,
            reduced_motion = $8,
            onboarding_completed = $9,
            updated_at = NOW()
        WHERE user_id = $1
        RETURNING user_id, display_name, year_word, primary_color, secondary_color,
                  theme_mode, scene_preference, reduced_motion, timezone,
                  onboarding_completed, notifications_enabled, hidden_home
        "#,
    )
    .bind(user_id)
    .bind(display_name)
    .bind(year_word)
    .bind(primary_color)
    .bind(secondary_color)
    .bind(theme_mode)
    .bind(scene_preference)
    .bind(reduced_motion)
    .bind(onboarding_completed)
    .fetch_one(pool)
    .await?;

    Ok(UserPreferences {
        user_id: r.get("user_id"),
        display_name: r.get("display_name"),
        year_word: r.get("year_word"),
        primary_color: r.get("primary_color"),
        secondary_color: r.get("secondary_color"),
        theme_mode: r.get("theme_mode"),
        scene_preference: r.get("scene_preference"),
        reduced_motion: r.get("reduced_motion"),
        timezone: r.get("timezone"),
        hidden_home: r.get("hidden_home"),
        onboarding_completed: r.get("onboarding_completed"),
        notifications_enabled: r.get("notifications_enabled"),
    })
}

/// Update task completion or title scoped by `user_id`.
pub async fn update_task_completed(
    pool: &PgPool,
    user_id: Uuid,
    task_id: Uuid,
    completed: bool,
) -> Result<Option<TaskItem>, sqlx::Error> {
    let r = sqlx::query(
        r#"
        UPDATE tasks
        SET completed = $3,
            completed_at = CASE WHEN $3 THEN COALESCE(completed_at, NOW()) ELSE NULL END,
            updated_at = NOW()
        WHERE id = $1 AND user_id = $2
        RETURNING id, user_id, title, notes, completed, priority, due_date,
                  completed_at, sort_order, created_at, recurrence, parent_id, category, tags,
                  (SELECT coalesce(sum(f.actual_minutes),0)::bigint FROM focus_sessions f
                   WHERE f.user_id=$2 AND f.task_id=$1 AND f.mode<>'break' AND f.actual_minutes>0
                   AND f.ended_at BETWEEN f.started_at AND now()) AS focus_minutes
        "#,
    )
    .bind(task_id)
    .bind(user_id)
    .bind(completed)
    .fetch_optional(pool)
    .await?;

    Ok(r.map(|r| TaskItem {
        id: r.get("id"),
        user_id: r.get("user_id"),
        title: r.get("title"),
        notes: r.get("notes"),
        completed: r.get("completed"),
        priority: r.get("priority"),
        due_date: r.get("due_date"),
        completed_at: r.get("completed_at"),
        recurrence: r.get("recurrence"),
        parent_id: r.get("parent_id"),
        category: r.get("category"),
        tags: r.get("tags"),
        focus_minutes: r.get("focus_minutes"),
        sort_order: r.get("sort_order"),
        created_at: r.get("created_at"),
    }))
}

/// List habits with today's completion flag and current consecutive streak.
pub async fn list_habits(
    pool: &PgPool,
    user_id: Uuid,
    today: NaiveDate,
) -> Result<Vec<yearcraft_shared::HabitItem>, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT id, user_id, name, icon, color, target_per_week, active, sort_order,routine,weekdays,prompt_at,quantity_target,unit,stats.quantity,stats.recorded_target,stats.recorded_unit,
               strpos(weekdays,extract(isodow FROM $2::date)::int::text)>0 AS scheduled,
               coalesce(stats.rest,false) AS rest,stats.skips,stats.done
        FROM habits LEFT JOIN LATERAL (
          SELECT max(quantity) FILTER(WHERE logged_on=$2) quantity,max(l.quantity_target) FILTER(WHERE logged_on=$2) recorded_target,max(l.unit) FILTER(WHERE logged_on=$2) recorded_unit,bool_or(skipped AND logged_on=$2) rest,count(*) FILTER(WHERE skipped) skips,
                 count(*) FILTER(WHERE completed) done FROM habit_logs l
          WHERE l.user_id=$1 AND l.habit_id=habits.id AND logged_on BETWEEN $2::date-27 AND $2
        ) stats ON TRUE
        WHERE user_id = $1 AND active = TRUE
        ORDER BY routine,sort_order ASC, created_at ASC
        "#,
    )
    .bind(user_id)
    .bind(today)
    .fetch_all(pool)
    .await?;

    let logs = sqlx::query(
        r#"
        SELECT habit_id, logged_on
        FROM habit_logs
        WHERE user_id = $1 AND completed = TRUE AND logged_on >= $2
        ORDER BY logged_on DESC
        "#,
    )
    .bind(user_id)
    .bind(today - chrono::Duration::days(60))
    .fetch_all(pool)
    .await?;

    let mut by_habit: std::collections::HashMap<Uuid, std::collections::HashSet<NaiveDate>> =
        std::collections::HashMap::new();
    for l in logs {
        let hid: Uuid = l.get("habit_id");
        let d: NaiveDate = l.get("logged_on");
        by_habit.entry(hid).or_default().insert(d);
    }

    Ok(rows
        .into_iter()
        .map(|r| {
            let hid: Uuid = r.get("id");
            let dates = by_habit.get(&hid);
            let completed_today = dates.map(|s| s.contains(&today)).unwrap_or(false);
            let mut streak = 0u32;
            if let Some(set) = dates {
                let mut cursor = if completed_today {
                    today
                } else {
                    today - chrono::Duration::days(1)
                };
                while set.contains(&cursor) {
                    streak += 1;
                    cursor -= chrono::Duration::days(1);
                }
            }
            let week_dots = (0..7)
                .rev()
                .map(|days_ago| {
                    let d = today - chrono::Duration::days(days_ago);
                    dates.map(|s| s.contains(&d)).unwrap_or(false)
                })
                .collect();

            yearcraft_shared::HabitItem {
                quantity: r.get("quantity"),
                quantity_target: r.get("quantity_target"),
                unit: r.get("unit"),
                recorded_target: r.get("recorded_target"),
                recorded_unit: r.get("recorded_unit"),
                prompt_at: r.get("prompt_at"),
                routine: r.get("routine"),
                weekdays: r.get("weekdays"),
                scheduled_today: r.get("scheduled"),
                skipped_today: r.get("rest"),
                recent_skips: r.get("skips"),
                recent_done: r.get("done"),
                id: hid,
                user_id: r.get("user_id"),
                name: r.get("name"),
                icon: r.get("icon"),
                color: r.get("color"),
                target_per_week: r.get("target_per_week"),
                active: r.get("active"),
                sort_order: r.get("sort_order"),
                current_streak: streak,
                completed_today,
                week_dots,
            }
        })
        .collect())
}

/// Delete a habit scoped by `user_id`.
pub async fn delete_habit(
    pool: &PgPool,
    user_id: Uuid,
    habit_id: Uuid,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM habits WHERE id = $1 AND user_id = $2")
        .bind(habit_id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

/// Fetch a single journal entry by date scoped by `user_id`.
pub async fn get_journal_by_date(
    pool: &PgPool,
    user_id: Uuid,
    entry_date: NaiveDate,
) -> Result<Option<JournalEntry>, sqlx::Error> {
    let r = sqlx::query(
        r#"
        SELECT id, user_id, entry_date, title, content, updated_at
        FROM journal_entries
        WHERE user_id = $1 AND entry_date = $2
        "#,
    )
    .bind(user_id)
    .bind(entry_date)
    .fetch_optional(pool)
    .await?;

    Ok(r.map(|r| JournalEntry {
        id: r.get("id"),
        user_id: r.get("user_id"),
        entry_date: r.get("entry_date"),
        title: r.get("title"),
        content: r.get("content"),
        updated_at: r.get("updated_at"),
    }))
}

/// List calendar events scoped by `user_id`.
pub async fn list_calendar_events(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Vec<CalendarEvent>, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT id, user_id, title, description, event_date, start_time, end_time,
               category, color, all_day
        FROM calendar_events
        WHERE user_id = $1
        ORDER BY event_date ASC, created_at ASC
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| CalendarEvent {
            id: r.get("id"),
            user_id: r.get("user_id"),
            title: r.get("title"),
            description: r.get("description"),
            event_date: r.get("event_date"),
            start_time: r.get("start_time"),
            end_time: r.get("end_time"),
            category: r.get("category"),
            color: r.get("color"),
            all_day: r.get("all_day"),
        })
        .collect())
}

/// Delete a calendar event scoped by `user_id`.
pub async fn delete_calendar_event(
    pool: &PgPool,
    user_id: Uuid,
    event_id: Uuid,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM calendar_events WHERE id = $1 AND user_id = $2")
        .bind(event_id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

/// Fetch health log for a specific date scoped by `user_id`.
pub async fn get_health_log(
    pool: &PgPool,
    user_id: Uuid,
    logged_on: NaiveDate,
) -> Result<Option<HealthLog>, sqlx::Error> {
    let r = sqlx::query(
        r#"
        SELECT id, user_id, logged_on, water_glasses, sleep_hours, sleep_quality, steps, notes
        FROM health_logs
        WHERE user_id = $1 AND logged_on = $2
        "#,
    )
    .bind(user_id)
    .bind(logged_on)
    .fetch_optional(pool)
    .await?;

    Ok(r.map(|r| HealthLog {
        id: r.get("id"),
        user_id: r.get("user_id"),
        logged_on: r.get("logged_on"),
        water_glasses: r.get("water_glasses"),
        sleep_hours: r.get("sleep_hours"),
        sleep_quality: r.get("sleep_quality"),
        steps: r.get("steps"),
        notes: r.get("notes"),
    }))
}

/// Upsert daily health log including sleep quality.
#[allow(clippy::too_many_arguments)]
pub async fn upsert_health_log_full(
    pool: &PgPool,
    user_id: Uuid,
    logged_on: NaiveDate,
    water_glasses: i16,
    sleep_hours: Option<Decimal>,
    sleep_quality: Option<i16>,
    steps: i32,
) -> Result<HealthLog, sqlx::Error> {
    let r = sqlx::query(
        r#"
        INSERT INTO health_logs (user_id, logged_on, water_glasses, sleep_hours, sleep_quality, steps)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (user_id, logged_on)
        DO UPDATE SET water_glasses = EXCLUDED.water_glasses,
                      sleep_hours = EXCLUDED.sleep_hours,
                      sleep_quality = EXCLUDED.sleep_quality,
                      steps = EXCLUDED.steps,
                      updated_at = NOW()
        RETURNING id, user_id, logged_on, water_glasses, sleep_hours, sleep_quality, steps, notes
        "#,
    )
    .bind(user_id)
    .bind(logged_on)
    .bind(water_glasses.clamp(0, 30))
    .bind(sleep_hours)
    .bind(sleep_quality.map(|q| q.clamp(1, 5)))
    .bind(steps.max(0))
    .fetch_one(pool)
    .await?;

    Ok(HealthLog {
        id: r.get("id"),
        user_id: r.get("user_id"),
        logged_on: r.get("logged_on"),
        water_glasses: r.get("water_glasses"),
        sleep_hours: r.get("sleep_hours"),
        sleep_quality: r.get("sleep_quality"),
        steps: r.get("steps"),
        notes: r.get("notes"),
    })
}

/// Create a workout scoped by `user_id`.
pub async fn create_workout(
    pool: &PgPool,
    user_id: Uuid,
    logged_on: NaiveDate,
    workout_type: &str,
    duration_minutes: i32,
    calories: Option<i32>,
    notes: Option<&str>,
) -> Result<WorkoutItem, sqlx::Error> {
    let r = sqlx::query(
        r#"
        INSERT INTO workouts (user_id, logged_on, workout_type, duration_minutes, calories, notes)
        VALUES ($1, $2, $3, $4, $5, $6)
        RETURNING id, user_id, logged_on, workout_type, duration_minutes, calories, notes
        "#,
    )
    .bind(user_id)
    .bind(logged_on)
    .bind(workout_type)
    .bind(duration_minutes.clamp(1, 1440))
    .bind(calories)
    .bind(notes)
    .fetch_one(pool)
    .await?;

    Ok(WorkoutItem {
        id: r.get("id"),
        user_id: r.get("user_id"),
        logged_on: r.get("logged_on"),
        workout_type: r.get("workout_type"),
        duration_minutes: r.get("duration_minutes"),
        calories: r.get("calories"),
        notes: r.get("notes"),
    })
}

/// Delete a workout scoped by `user_id`.
pub async fn delete_workout(
    pool: &PgPool,
    user_id: Uuid,
    workout_id: Uuid,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM workouts WHERE id = $1 AND user_id = $2")
        .bind(workout_id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

/// List meals/groceries scoped by `user_id`.
pub async fn list_meals(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Vec<yearcraft_shared::MealItem>, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT id, logged_on, meal_type, description, checked
        FROM meals
        WHERE user_id = $1
        ORDER BY logged_on DESC, created_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| yearcraft_shared::MealItem {
            id: r.get("id"),
            logged_on: r.get("logged_on"),
            meal_type: r.get("meal_type"),
            description: r.get("description"),
            checked: r.get("checked"),
        })
        .collect())
}

/// Create a meal/grocery item scoped by `user_id`.
pub async fn create_meal(
    pool: &PgPool,
    user_id: Uuid,
    logged_on: NaiveDate,
    meal_type: &str,
    description: &str,
) -> Result<yearcraft_shared::MealItem, sqlx::Error> {
    let normalized = meal_type.trim().to_ascii_lowercase();
    let mt = match normalized.as_str() {
        "breakfast" | "lunch" | "dinner" | "snack" | "grocery" => normalized.as_str(),
        _ => "snack",
    };
    let r = sqlx::query(
        r#"
        INSERT INTO meals (user_id, logged_on, meal_type, description)
        VALUES ($1, $2, $3, $4)
        RETURNING id, logged_on, meal_type, description, checked
        "#,
    )
    .bind(user_id)
    .bind(logged_on)
    .bind(mt)
    .bind(description)
    .fetch_one(pool)
    .await?;
    Ok(yearcraft_shared::MealItem {
        id: r.get("id"),
        logged_on: r.get("logged_on"),
        meal_type: r.get("meal_type"),
        description: r.get("description"),
        checked: r.get("checked"),
    })
}

/// Toggle meal/grocery checked state scoped by `user_id`.
pub async fn toggle_meal(
    pool: &PgPool,
    user_id: Uuid,
    meal_id: Uuid,
    checked: bool,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("UPDATE meals SET checked = $3 WHERE id = $1 AND user_id = $2")
        .bind(meal_id)
        .bind(user_id)
        .bind(checked)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

/// Delete a meal/grocery item scoped by `user_id`.
pub async fn delete_meal(pool: &PgPool, user_id: Uuid, meal_id: Uuid) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM meals WHERE id = $1 AND user_id = $2")
        .bind(meal_id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

/// Delete a goal scoped by `user_id`.
pub async fn delete_goal(pool: &PgPool, user_id: Uuid, goal_id: Uuid) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM goals WHERE id = $1 AND user_id = $2")
        .bind(goal_id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

/// Delete a financial transaction scoped by `user_id`.
pub async fn delete_transaction(
    pool: &PgPool,
    user_id: Uuid,
    tx_id: Uuid,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM transactions WHERE id = $1 AND user_id = $2")
        .bind(tx_id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

/// Upsert the user's primary savings goal target.
pub async fn upsert_primary_savings_goal(
    pool: &PgPool,
    user_id: Uuid,
    title: &str,
    target_amount: Decimal,
    current: Option<Decimal>,
    deadline: Option<NaiveDate>,
    clear_deadline: bool,
) -> Result<SavingsGoal, sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await?;
    let existing = sqlx::query(
        "SELECT id FROM savings_goals WHERE user_id = $1 ORDER BY created_at ASC LIMIT 1",
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await?;
    let r = if let Some(row) = existing {
        let id: Uuid = row.get("id");
        sqlx::query(
            r#"
            UPDATE savings_goals
            SET title = $3, target_amount = $4,current_amount=coalesce($5,current_amount),target_date=CASE WHEN $7 THEN NULL ELSE coalesce($6,target_date) END, updated_at = NOW()
            WHERE id = $1 AND user_id = $2
            RETURNING id, user_id, title, target_amount, current_amount, target_date
            "#,
        )
        .bind(id)
        .bind(user_id)
        .bind(title)
        .bind(target_amount).bind(current).bind(deadline).bind(clear_deadline)
        .fetch_one(&mut *tx)
        .await?
    } else {
        sqlx::query(
            r#"
            INSERT INTO savings_goals (user_id, title, target_amount, current_amount,target_date)
            VALUES ($1, $2, $3, coalesce($4::numeric,0),$5)
            RETURNING id, user_id, title, target_amount, current_amount, target_date
            "#,
        )
        .bind(user_id)
        .bind(title)
        .bind(target_amount)
        .bind(current)
        .bind(deadline)
        .fetch_one(&mut *tx)
        .await?
    };

    tx.commit().await?;
    Ok(SavingsGoal {
        id: r.get("id"),
        user_id: r.get("user_id"),
        title: r.get("title"),
        target_amount: r.get("target_amount"),
        current_amount: r.get("current_amount"),
        target_date: r.get("target_date"),
    })
}

/// List content items scoped by `user_id`.
pub async fn list_content_items(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Vec<ContentItem>, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT id, user_id, title, body, platform, status, scheduled_date, notes
        FROM content_items
        WHERE user_id = $1
        ORDER BY created_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| ContentItem {
            id: r.get("id"),
            user_id: r.get("user_id"),
            title: r.get("title"),
            body: r.get("body"),
            platform: r.get("platform"),
            status: r.get("status"),
            scheduled_date: r.get("scheduled_date"),
            notes: r.get("notes"),
        })
        .collect())
}

/// Update content item status scoped by `user_id`.
pub async fn update_content_status(
    pool: &PgPool,
    user_id: Uuid,
    item_id: Uuid,
    status: &str,
) -> Result<bool, sqlx::Error> {
    let st = match status.trim().to_ascii_lowercase().as_str() {
        "idea" | "draft" | "scheduled" | "published" => status.trim().to_ascii_lowercase(),
        _ => return Ok(false),
    };
    let res = sqlx::query(
        "UPDATE content_items SET status = $3, updated_at = NOW() WHERE id = $1 AND user_id = $2",
    )
    .bind(item_id)
    .bind(user_id)
    .bind(st)
    .execute(pool)
    .await?;
    Ok(res.rows_affected() > 0)
}

/// Delete a content item scoped by `user_id`.
pub async fn delete_content_item(
    pool: &PgPool,
    user_id: Uuid,
    item_id: Uuid,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM content_items WHERE id = $1 AND user_id = $2")
        .bind(item_id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

/// List vision board cards scoped by `user_id`.
pub async fn list_vision_items(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Vec<VisionBoardItem>, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT id, user_id, title, note, image_url, goal_id, pos_x, pos_y, width, height
        FROM vision_board_items
        WHERE user_id = $1
        ORDER BY sort_order ASC, created_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| VisionBoardItem {
            id: r.get("id"),
            user_id: r.get("user_id"),
            title: r.get("title"),
            note: r.get("note"),
            image_url: r.get("image_url"),
            goal_id: r.get("goal_id"),
            pos_x: r.get("pos_x"),
            pos_y: r.get("pos_y"),
            width: r.get("width"),
            height: r.get("height"),
        })
        .collect())
}

/// Create a vision board card with optional validated image URL.
pub async fn create_vision_item_with_image(
    pool: &PgPool,
    user_id: Uuid,
    title: &str,
    note: &str,
    image_url: Option<&str>,
) -> Result<VisionBoardItem, sqlx::Error> {
    let r = sqlx::query(
        r#"
        INSERT INTO vision_board_items (user_id, title, note, image_url)
        VALUES ($1, $2, $3, $4)
        RETURNING id, user_id, title, note, image_url, goal_id, pos_x, pos_y, width, height
        "#,
    )
    .bind(user_id)
    .bind(title)
    .bind(note)
    .bind(image_url)
    .fetch_one(pool)
    .await?;
    Ok(VisionBoardItem {
        id: r.get("id"),
        user_id: r.get("user_id"),
        title: r.get("title"),
        note: r.get("note"),
        image_url: r.get("image_url"),
        goal_id: r.get("goal_id"),
        pos_x: r.get("pos_x"),
        pos_y: r.get("pos_y"),
        width: r.get("width"),
        height: r.get("height"),
    })
}

/// Delete a vision board card scoped by `user_id`.
pub async fn delete_vision_item(
    pool: &PgPool,
    user_id: Uuid,
    item_id: Uuid,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM vision_board_items WHERE id = $1 AND user_id = $2")
        .bind(item_id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

/// List monthly resets scoped by `user_id`.
pub async fn list_monthly_resets(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Vec<MonthlyReset>, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT id, user_id, month_year, achievements, challenges, habit_reflection,
               goal_reflection, financial_reflection, lessons, next_priorities, updated_at
        FROM monthly_resets
        WHERE user_id = $1
        ORDER BY month_year DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| MonthlyReset {
            id: r.get("id"),
            user_id: r.get("user_id"),
            month_year: r.get("month_year"),
            achievements: r.get("achievements"),
            challenges: r.get("challenges"),
            habit_reflection: r.get("habit_reflection"),
            goal_reflection: r.get("goal_reflection"),
            financial_reflection: r.get("financial_reflection"),
            lessons: r.get("lessons"),
            next_priorities: r.get("next_priorities"),
            updated_at: r.get("updated_at"),
        })
        .collect())
}

/// Upsert full monthly reset reflection scoped by `user_id`.
#[allow(clippy::too_many_arguments)]
pub async fn upsert_monthly_reset_full(
    pool: &PgPool,
    user_id: Uuid,
    month_year: &str,
    achievements: &str,
    challenges: &str,
    lessons: &str,
    next_priorities: &str,
) -> Result<MonthlyReset, sqlx::Error> {
    let r = sqlx::query(
        r#"
        INSERT INTO monthly_resets (user_id, month_year, achievements, challenges, lessons, next_priorities)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (user_id, month_year)
        DO UPDATE SET achievements = EXCLUDED.achievements,
                      challenges = EXCLUDED.challenges,
                      lessons = EXCLUDED.lessons,
                      next_priorities = EXCLUDED.next_priorities,
                      updated_at = NOW()
        RETURNING id, user_id, month_year, achievements, challenges, habit_reflection,
                  goal_reflection, financial_reflection, lessons, next_priorities, updated_at
        "#,
    )
    .bind(user_id)
    .bind(month_year)
    .bind(achievements)
    .bind(challenges)
    .bind(lessons)
    .bind(next_priorities)
    .fetch_one(pool)
    .await?;
    Ok(MonthlyReset {
        id: r.get("id"),
        user_id: r.get("user_id"),
        month_year: r.get("month_year"),
        achievements: r.get("achievements"),
        challenges: r.get("challenges"),
        habit_reflection: r.get("habit_reflection"),
        goal_reflection: r.get("goal_reflection"),
        financial_reflection: r.get("financial_reflection"),
        lessons: r.get("lessons"),
        next_priorities: r.get("next_priorities"),
        updated_at: r.get("updated_at"),
    })
}

/// Update ONLY today's water glasses without overwriting sleep, quality, or steps.
/// Fixes the cross-module data-loss bug between Today and Health.
pub async fn upsert_water_only(
    pool: &PgPool,
    user_id: Uuid,
    logged_on: NaiveDate,
    water_glasses: i16,
) -> Result<HealthLog, sqlx::Error> {
    let r = sqlx::query(
        r#"
        INSERT INTO health_logs (user_id, logged_on, water_glasses)
        VALUES ($1, $2, $3)
        ON CONFLICT (user_id, logged_on)
        DO UPDATE SET water_glasses = EXCLUDED.water_glasses,
                      updated_at = NOW()
        RETURNING id, user_id, logged_on, water_glasses, sleep_hours, sleep_quality, steps, notes
        "#,
    )
    .bind(user_id)
    .bind(logged_on)
    .bind(water_glasses.clamp(0, 30))
    .fetch_one(pool)
    .await?;

    Ok(HealthLog {
        id: r.get("id"),
        user_id: r.get("user_id"),
        logged_on: r.get("logged_on"),
        water_glasses: r.get("water_glasses"),
        sleep_hours: r.get("sleep_hours"),
        sleep_quality: r.get("sleep_quality"),
        steps: r.get("steps"),
        notes: r.get("notes"),
    })
}

/// Create a milestone on a goal owned by `user_id`.
pub async fn create_goal_milestone(
    pool: &PgPool,
    user_id: Uuid,
    goal_id: Uuid,
    title: &str,
) -> Result<Option<GoalMilestone>, sqlx::Error> {
    let owns = sqlx::query("SELECT 1 FROM goals WHERE id = $1 AND user_id = $2")
        .bind(goal_id)
        .bind(user_id)
        .fetch_optional(pool)
        .await?
        .is_some();
    if !owns {
        return Ok(None);
    }
    let r = sqlx::query(
        r#"
        INSERT INTO goal_milestones (user_id, goal_id, title)
        VALUES ($1, $2, $3)
        RETURNING id, goal_id, title, completed, sort_order, completed_at
        "#,
    )
    .bind(user_id)
    .bind(goal_id)
    .bind(title)
    .fetch_one(pool)
    .await?;
    Ok(Some(GoalMilestone {
        completed_at: r.get("completed_at"),
        id: r.get("id"),
        goal_id: r.get("goal_id"),
        title: r.get("title"),
        completed: r.get("completed"),
        sort_order: r.get("sort_order"),
    }))
}

/// Toggle a milestone completion state strictly scoped by `user_id`.
pub async fn toggle_goal_milestone(
    pool: &PgPool,
    user_id: Uuid,
    milestone_id: Uuid,
    completed: bool,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query(
        r#"
        UPDATE goal_milestones
        SET completed = $3,
            completed_at = CASE WHEN $3 THEN COALESCE(completed_at, NOW()) ELSE NULL END
        WHERE id = $1 AND user_id = $2
        "#,
    )
    .bind(milestone_id)
    .bind(user_id)
    .bind(completed)
    .execute(pool)
    .await?;
    Ok(res.rows_affected() > 0)
}

/// Delete a milestone strictly scoped by `user_id`.
pub async fn delete_goal_milestone(
    pool: &PgPool,
    user_id: Uuid,
    milestone_id: Uuid,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM goal_milestones WHERE id = $1 AND user_id = $2")
        .bind(milestone_id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

/// Fetch real user currency and planning year preferences.
pub async fn get_user_locale_prefs(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<(String, i16), sqlx::Error> {
    let row =
        sqlx::query("SELECT currency, planning_year FROM user_preferences WHERE user_id = $1")
            .bind(user_id)
            .fetch_optional(pool)
            .await?;
    Ok(row
        .map(|r| (r.get("currency"), r.get("planning_year")))
        .unwrap_or_else(|| ("INR".to_string(), 2027)))
}

/// Persist user currency and planning year preferences.
pub async fn update_user_locale_prefs(
    pool: &PgPool,
    user_id: Uuid,
    currency: &str,
    planning_year: i16,
) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT currency FROM user_preferences WHERE user_id=$1 FOR UPDATE")
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await?;
    sqlx::query(
        "UPDATE user_preferences SET currency = $2, planning_year = $3, updated_at = NOW() WHERE user_id = $1
         AND (currency=$2 OR NOT EXISTS (
            SELECT FROM transactions WHERE user_id=$1 UNION ALL SELECT FROM budgets WHERE user_id=$1
            UNION ALL SELECT FROM savings_goals WHERE user_id=$1 UNION ALL SELECT FROM cash_accounts WHERE user_id=$1
            UNION ALL SELECT FROM cash_rules WHERE user_id=$1 UNION ALL SELECT FROM savings_entries WHERE user_id=$1
         )) RETURNING user_id",
    )
    .bind(user_id)
    .bind(currency)
    .bind(planning_year.clamp(2024, 2035))
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Compute real monthly activity summary for Monthly Reset.
pub async fn get_monthly_summary(
    pool: &PgPool,
    user_id: Uuid,
    month_year: &str,
    start: NaiveDate,
    end: NaiveDate,
) -> Result<yearcraft_shared::MonthlySummary, sqlx::Error> {
    let tasks_completed: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM tasks WHERE user_id = $1 AND completed = TRUE AND COALESCE(due_date, created_at::date) BETWEEN $2 AND $3",
    )
    .bind(user_id)
    .bind(start)
    .bind(end)
    .fetch_one(pool)
    .await?;

    let habit_checkins: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM habit_logs WHERE user_id = $1 AND completed = TRUE AND logged_on BETWEEN $2 AND $3",
    )
    .bind(user_id)
    .bind(start)
    .bind(end)
    .fetch_one(pool)
    .await?;

    let goals_completed: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM goals WHERE user_id = $1 AND progress = 100 AND completed_at::date BETWEEN $2 AND $3",
    )
    .bind(user_id)
    .bind(start)
    .bind(end)
    .fetch_one(pool)
    .await?;

    let moods_logged: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM daily_moods WHERE user_id = $1 AND logged_on BETWEEN $2 AND $3",
    )
    .bind(user_id)
    .bind(start)
    .bind(end)
    .fetch_one(pool)
    .await?;

    let tx_rows = sqlx::query(
        "SELECT amount, is_income FROM transactions WHERE user_id = $1 AND occurred_on BETWEEN $2 AND $3",
    )
    .bind(user_id)
    .bind(start)
    .bind(end)
    .fetch_all(pool)
    .await?;

    let mut total_income = Decimal::ZERO;
    let mut total_expenses = Decimal::ZERO;
    for r in tx_rows {
        let amt: Decimal = r.get("amount");
        let inc: bool = r.get("is_income");
        if inc {
            total_income += amt;
        } else {
            total_expenses += amt;
        }
    }

    Ok(yearcraft_shared::MonthlySummary {
        month_year: month_year.to_string(),
        tasks_completed,
        habit_checkins,
        goals_completed,
        moods_logged,
        total_income,
        total_expenses,
        net_balance: total_income - total_expenses,
    })
}

/// Build real authenticated dashboard snapshot from Neon PostgreSQL.
/// All independent queries execute concurrently via `tokio::try_join!` to avoid
/// stacked remote round-trip latency (~8x faster on Neon PostgreSQL).
pub async fn get_dashboard_snapshot(
    pool: &PgPool,
    user_id: Uuid,
    today: NaiveDate,
) -> Result<yearcraft_shared::DashboardSnapshot, sqlx::Error> {
    let (
        tasks,
        habits,
        events,
        goals,
        txs,
        health,
        journal,
        locale_prefs,
        (hidden_home, onboarding_completed),
    ) = tokio::try_join!(
        list_tasks(pool, user_id, None),
        list_habits(pool, user_id, today),
        list_calendar_events(pool, user_id),
        list_goals(pool, user_id),
        list_transactions(pool, user_id),
        get_health_log(pool, user_id, today),
        get_journal_by_date(pool, user_id, today),
        get_user_locale_prefs(pool, user_id),
        sqlx::query_as::<_, (Vec<String>, bool)>(
            "SELECT hidden_home,onboarding_completed FROM user_preferences WHERE user_id=$1"
        )
        .bind(user_id)
        .fetch_one(pool),
    )?;

    let open_tasks = tasks.iter().filter(|t| !t.completed).count() as i64;
    let completed_tasks_today = tasks
        .iter()
        .filter(|t| t.completed && t.due_date == Some(today))
        .count() as i64;

    let active_habits = habits
        .iter()
        .filter(|h| h.completed_today || h.needs_checkin())
        .count() as i64;
    let habits_done_today = habits.iter().filter(|h| h.completed_today).count() as i64;

    let upcoming_events: Vec<CalendarEvent> = events
        .into_iter()
        .filter(|e| e.event_date >= today)
        .take(5)
        .collect();

    let active_goals = goals.iter().filter(|g| g.progress < 100).count() as i64;
    let vals: Vec<i16> = goals.iter().map(|g| g.progress).collect();
    let overall_goal_progress = yearcraft_shared::calc::overall_goal_progress(&vals);

    let finance_summary = yearcraft_shared::calc::compute_finance_summary(&txs);

    let (water_today, steps_today, sleep_hours_today) = match health {
        Some(h) => (h.water_glasses, h.steps, h.sleep_hours),
        None => (0, 0, None),
    };

    let latest_journal_excerpt = journal.and_then(|j| {
        let t = j.content.trim();
        if t.is_empty() {
            None
        } else {
            Some(t.chars().take(160).collect())
        }
    });

    let (currency, planning_year) = locale_prefs;

    Ok(yearcraft_shared::DashboardSnapshot {
        open_tasks,
        completed_tasks_today,
        active_habits,
        habits_done_today,
        upcoming_events,
        overall_goal_progress,
        active_goals,
        finance_summary,
        water_today,
        steps_today,
        sleep_hours_today,
        latest_journal_excerpt: latest_journal_excerpt
            .filter(|_| !hidden_home.iter().any(|name| name == "Journal")),
        hidden_home,
        onboarding_completed,
        currency,
        planning_year,
    })
}

/// Fetch per-user adaptive environment preferences (returns defaults if none stored yet).
pub async fn get_environment_prefs(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<yearcraft_shared::environment::EnvironmentPreferences, sqlx::Error> {
    let row = sqlx::query(
        r#"
        SELECT mode, fixed_scene, location_mode, city_label, approx_lat, approx_lon,
               timezone, backdrop_opacity_pct, weather_effects, reduced_motion, palette
        FROM user_environment_prefs
        WHERE user_id = $1
        "#,
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?;

    Ok(match row {
        Some(r) => yearcraft_shared::environment::EnvironmentPreferences {
            mode: r.get("mode"),
            fixed_scene: r.get("fixed_scene"),
            location_mode: r.get("location_mode"),
            city_label: r.get("city_label"),
            approx_lat: r.get("approx_lat"),
            approx_lon: r.get("approx_lon"),
            timezone: r.get("timezone"),
            palette: r.get("palette"),
            backdrop_opacity_pct: r.get("backdrop_opacity_pct"),
            weather_effects: r.get("weather_effects"),
            reduced_motion: r.get("reduced_motion"),
        },
        None => yearcraft_shared::environment::EnvironmentPreferences::default(),
    })
}

/// Persist per-user adaptive environment preferences with coarsened approximate coordinates.
pub async fn upsert_environment_prefs(
    pool: &PgPool,
    user_id: Uuid,
    prefs: &yearcraft_shared::environment::EnvironmentPreferences,
) -> Result<yearcraft_shared::environment::EnvironmentPreferences, sqlx::Error> {
    let approx_lat = prefs
        .approx_lat
        .map(yearcraft_shared::environment::round_approx_coord);
    let approx_lon = prefs
        .approx_lon
        .map(yearcraft_shared::environment::round_approx_coord);
    let opacity = prefs.backdrop_opacity_pct.clamp(0.0, 100.0);

    let r = sqlx::query(
        r#"
        INSERT INTO user_environment_prefs (
            user_id, mode, fixed_scene, location_mode, city_label,
            approx_lat, approx_lon, timezone, backdrop_opacity_pct,
            weather_effects, reduced_motion, palette, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, NOW())
        ON CONFLICT (user_id)
        DO UPDATE SET palette=EXCLUDED.palette,mode = EXCLUDED.mode,
                      fixed_scene = EXCLUDED.fixed_scene,
                      location_mode = EXCLUDED.location_mode,
                      city_label = EXCLUDED.city_label,
                      approx_lat = EXCLUDED.approx_lat,
                      approx_lon = EXCLUDED.approx_lon,
                      timezone = EXCLUDED.timezone,
                      backdrop_opacity_pct = EXCLUDED.backdrop_opacity_pct,
                      weather_effects = EXCLUDED.weather_effects,
                      reduced_motion = EXCLUDED.reduced_motion,
                      updated_at = NOW()
        RETURNING mode, fixed_scene, location_mode, city_label, approx_lat, approx_lon,
                  timezone, backdrop_opacity_pct, weather_effects, reduced_motion, palette
        "#,
    )
    .bind(user_id)
    .bind(prefs.mode.trim())
    .bind(prefs.fixed_scene.trim())
    .bind(prefs.location_mode.trim())
    .bind(prefs.city_label.trim())
    .bind(approx_lat)
    .bind(approx_lon)
    .bind(prefs.timezone.trim())
    .bind(opacity)
    .bind(prefs.weather_effects)
    .bind(prefs.reduced_motion)
    .bind(&prefs.palette)
    .fetch_one(pool)
    .await?;

    Ok(yearcraft_shared::environment::EnvironmentPreferences {
        mode: r.get("mode"),
        fixed_scene: r.get("fixed_scene"),
        location_mode: r.get("location_mode"),
        city_label: r.get("city_label"),
        approx_lat: r.get("approx_lat"),
        approx_lon: r.get("approx_lon"),
        timezone: r.get("timezone"),
        palette: r.get("palette"),
        backdrop_opacity_pct: r.get("backdrop_opacity_pct"),
        weather_effects: r.get("weather_effects"),
        reduced_motion: r.get("reduced_motion"),
    })
}

/// Fetch per-user Personal Intelligence consent flags (defaults all enabled).
pub async fn get_intelligence_prefs(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<yearcraft_shared::intelligence::IntelligencePreferences, sqlx::Error> {
    let row = sqlx::query(
        r#"
        SELECT enabled, finance_enabled, goals_enabled, scheduling_enabled,
               habits_enabled, wellness_enabled
        FROM intelligence_prefs
        WHERE user_id = $1
        "#,
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?;

    Ok(match row {
        Some(r) => yearcraft_shared::intelligence::IntelligencePreferences {
            enabled: r.get("enabled"),
            finance_enabled: r.get("finance_enabled"),
            goals_enabled: r.get("goals_enabled"),
            scheduling_enabled: r.get("scheduling_enabled"),
            habits_enabled: r.get("habits_enabled"),
            wellness_enabled: r.get("wellness_enabled"),
        },
        None => yearcraft_shared::intelligence::IntelligencePreferences::default(),
    })
}

/// Update per-user Personal Intelligence consent flags scoped strictly by `user_id`.
pub async fn upsert_intelligence_prefs(
    pool: &PgPool,
    user_id: Uuid,
    prefs: &yearcraft_shared::intelligence::IntelligencePreferences,
) -> Result<yearcraft_shared::intelligence::IntelligencePreferences, sqlx::Error> {
    let r = sqlx::query(
        r#"
        INSERT INTO intelligence_prefs (
            user_id, enabled, finance_enabled, goals_enabled,
            scheduling_enabled, habits_enabled, wellness_enabled, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, NOW())
        ON CONFLICT (user_id)
        DO UPDATE SET enabled = EXCLUDED.enabled,
                      finance_enabled = EXCLUDED.finance_enabled,
                      goals_enabled = EXCLUDED.goals_enabled,
                      scheduling_enabled = EXCLUDED.scheduling_enabled,
                      habits_enabled = EXCLUDED.habits_enabled,
                      wellness_enabled = EXCLUDED.wellness_enabled,
                      updated_at = NOW()
        RETURNING enabled, finance_enabled, goals_enabled, scheduling_enabled,
                  habits_enabled, wellness_enabled
        "#,
    )
    .bind(user_id)
    .bind(prefs.enabled)
    .bind(prefs.finance_enabled)
    .bind(prefs.goals_enabled)
    .bind(prefs.scheduling_enabled)
    .bind(prefs.habits_enabled)
    .bind(prefs.wellness_enabled)
    .fetch_one(pool)
    .await?;

    Ok(yearcraft_shared::intelligence::IntelligencePreferences {
        enabled: r.get("enabled"),
        finance_enabled: r.get("finance_enabled"),
        goals_enabled: r.get("goals_enabled"),
        scheduling_enabled: r.get("scheduling_enabled"),
        habits_enabled: r.get("habits_enabled"),
        wellness_enabled: r.get("wellness_enabled"),
    })
}

/// Reset all recommendation feedback for `user_id` (undo dismissed/snoozed insights).
pub async fn clear_recommendation_feedback(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<u64, sqlx::Error> {
    let res = sqlx::query("WITH cleared AS (DELETE FROM recommendation_feedback WHERE user_id=$1)
        UPDATE insights SET status=CASE WHEN current_version THEN 'active' ELSE 'superseded' END,decided_at=NULL,snooze_until=NULL WHERE user_id=$1 AND status IN ('dismissed','snoozed')")
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected())
}

/// Aggregate real sleep logs over the recent window strictly for `user_id`.
pub async fn get_recent_sleep_stats(
    pool: &PgPool,
    user_id: Uuid,
    since_date: NaiveDate,
) -> Result<(Vec<Uuid>, Option<Decimal>), sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT id,sleep_hours FROM health_logs
        WHERE user_id = $1 AND logged_on BETWEEN $2 AND $2::date + 13 AND sleep_hours IS NOT NULL
        "#,
    )
    .bind(user_id)
    .bind(since_date)
    .fetch_all(pool)
    .await?;

    let mut total = Decimal::ZERO;
    let mut ids = Vec::new();
    for r in rows {
        total += r.try_get::<Decimal, _>("sleep_hours")?;
        ids.push(r.try_get("id")?);
    }
    let avg = (!ids.is_empty()).then(|| total / Decimal::from(ids.len() as u64));
    Ok((ids, avg))
}

/// List recent Focus Studio sessions strictly scoped by `user_id`.
pub async fn list_focus_sessions(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Vec<yearcraft_shared::FocusSession>, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT id, user_id, task_id, mode, planned_minutes, actual_minutes,
               started_at, ended_at, notes,interruptions,started_at AT TIME ZONE zone AS local_start,
 (started_at AT TIME ZONE zone)::date=(now() AT TIME ZONE zone)::date AS today
 FROM focus_sessions CROSS JOIN (SELECT coalesce(e.timezone,p.timezone,'UTC') zone FROM user_preferences p LEFT JOIN user_environment_prefs e USING(user_id) WHERE user_id=$1) z
        WHERE user_id = $1
        ORDER BY started_at DESC
        LIMIT 1500
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| yearcraft_shared::FocusSession {
            local_start: r.get("local_start"),
            today: r.get("today"),
            interruptions: r.get("interruptions"),
            id: r.get("id"),
            user_id: r.get("user_id"),
            task_id: r.get("task_id"),
            mode: r.get("mode"),
            planned_minutes: r.get("planned_minutes"),
            actual_minutes: r.get("actual_minutes"),
            started_at: r.get("started_at"),
            ended_at: r.get("ended_at"),
            notes: r.get("notes"),
        })
        .collect())
}

/// Record a completed Focus Studio session strictly scoped by `user_id`.
pub async fn create_focus_session(
    pool: &PgPool,
    user_id: Uuid,
    req: &yearcraft_shared::CreateFocusSessionRequest,
) -> Result<yearcraft_shared::FocusSession, sqlx::Error> {
    let r = sqlx::query(
        r#"
        WITH zone AS (SELECT coalesce(e.timezone,p.timezone,'UTC') tz FROM user_preferences p LEFT JOIN user_environment_prefs e USING(user_id) WHERE user_id=$1)
 INSERT INTO focus_sessions AS f (id,interruptions,paused_ms,
            user_id, task_id, mode, planned_minutes, actual_minutes,
            started_at, ended_at, notes
        )
        SELECT $9,$10,$11,$1, $2, $3, $4, $5, $6, $7, $8
        WHERE $2::uuid IS NULL OR EXISTS(SELECT FROM tasks WHERE user_id=$1 AND id=$2)
        ON CONFLICT(id) DO UPDATE SET id=f.id WHERE f.user_id=$1 AND f.started_at=$6 AND f.task_id IS NOT DISTINCT FROM $2
 RETURNING interruptions,started_at AT TIME ZONE (SELECT tz FROM zone) AS local_start,
 (started_at AT TIME ZONE (SELECT tz FROM zone))::date=(now() AT TIME ZONE (SELECT tz FROM zone))::date AS today,id, user_id, task_id, mode, planned_minutes, actual_minutes,
                  started_at, ended_at, notes
        "#,
    )
    .bind(user_id)
    .bind(req.task_id)
    .bind(req.mode.trim())
    .bind(req.planned_minutes.clamp(0, 480))
    .bind(req.actual_minutes.clamp(0, 1440))
    .bind(req.started_at)
    .bind(req.ended_at)
    .bind(req.notes.as_deref().unwrap_or("").trim())
    .bind(req.session_id).bind(req.interruptions).bind(req.paused_ms).fetch_one(pool)
    .await?;
    Ok(yearcraft_shared::FocusSession {
        local_start: r.get("local_start"),
        today: r.get("today"),
        interruptions: r.get("interruptions"),
        id: r.get("id"),
        user_id: r.get("user_id"),
        task_id: r.get("task_id"),
        mode: r.get("mode"),
        planned_minutes: r.get("planned_minutes"),
        actual_minutes: r.get("actual_minutes"),
        started_at: r.get("started_at"),
        ended_at: r.get("ended_at"),
        notes: r.get("notes"),
    })
}

/// Delete a Focus Studio session owned by `user_id`.
pub async fn delete_focus_session(
    pool: &PgPool,
    user_id: Uuid,
    session_id: Uuid,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM focus_sessions WHERE id = $1 AND user_id = $2")
        .bind(session_id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

/// Load customizable daily targets & phase schedule hours strictly for `user_id`.
pub async fn get_personal_targets(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<yearcraft_shared::PersonalTargets, sqlx::Error> {
    let row = sqlx::query(
        r#"
        SELECT water_target_glasses, steps_target, sleep_target_hours, focus_target_minutes,
               morning_start_hour, afternoon_start_hour, evening_start_hour, night_start_hour
        FROM user_personal_targets
        WHERE user_id = $1
        "#,
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?;

    Ok(match row {
        Some(r) => yearcraft_shared::PersonalTargets {
            water_target_glasses: r.get("water_target_glasses"),
            steps_target: r.get("steps_target"),
            sleep_target_hours: r.get("sleep_target_hours"),
            focus_target_minutes: r.get("focus_target_minutes"),
            morning_start_hour: r.get("morning_start_hour"),
            afternoon_start_hour: r.get("afternoon_start_hour"),
            evening_start_hour: r.get("evening_start_hour"),
            night_start_hour: r.get("night_start_hour"),
        },
        None => yearcraft_shared::PersonalTargets::default(),
    })
}

/// Persist customizable daily targets & phase schedule hours strictly for `user_id`.
pub async fn upsert_personal_targets(
    pool: &PgPool,
    user_id: Uuid,
    t: &yearcraft_shared::PersonalTargets,
) -> Result<yearcraft_shared::PersonalTargets, sqlx::Error> {
    let r = sqlx::query(
        r#"
        INSERT INTO user_personal_targets (
            user_id, water_target_glasses, steps_target, sleep_target_hours, focus_target_minutes,
            morning_start_hour, afternoon_start_hour, evening_start_hour, night_start_hour, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, NOW())
        ON CONFLICT (user_id)
        DO UPDATE SET water_target_glasses = EXCLUDED.water_target_glasses,
                      steps_target = EXCLUDED.steps_target,
                      sleep_target_hours = EXCLUDED.sleep_target_hours,
                      focus_target_minutes = EXCLUDED.focus_target_minutes,
                      morning_start_hour = EXCLUDED.morning_start_hour,
                      afternoon_start_hour = EXCLUDED.afternoon_start_hour,
                      evening_start_hour = EXCLUDED.evening_start_hour,
                      night_start_hour = EXCLUDED.night_start_hour,
                      updated_at = NOW()
        RETURNING water_target_glasses, steps_target, sleep_target_hours, focus_target_minutes,
                  morning_start_hour, afternoon_start_hour, evening_start_hour, night_start_hour
        "#,
    )
    .bind(user_id)
    .bind(t.water_target_glasses.clamp(1, 30))
    .bind(t.steps_target.clamp(500, 100_000))
    .bind(t.sleep_target_hours.clamp(3.0, 16.0))
    .bind(t.focus_target_minutes.clamp(10, 720))
    .bind(t.morning_start_hour.clamp(0, 23))
    .bind(t.afternoon_start_hour.clamp(0, 23))
    .bind(t.evening_start_hour.clamp(0, 23))
    .bind(t.night_start_hour.clamp(0, 23))
    .fetch_one(pool)
    .await?;

    Ok(yearcraft_shared::PersonalTargets {
        water_target_glasses: r.get("water_target_glasses"),
        steps_target: r.get("steps_target"),
        sleep_target_hours: r.get("sleep_target_hours"),
        focus_target_minutes: r.get("focus_target_minutes"),
        morning_start_hour: r.get("morning_start_hour"),
        afternoon_start_hour: r.get("afternoon_start_hour"),
        evening_start_hour: r.get("evening_start_hour"),
        night_start_hour: r.get("night_start_hour"),
    })
}

/// Load persistent wellness reminder schedule & quiet hours strictly for `user_id`.
pub async fn get_wellness_prefs(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<yearcraft_shared::wellness::WellnessSchedulePrefs, sqlx::Error> {
    let row = sqlx::query(
        r#"
        SELECT enabled, interval_minutes, quiet_start_hour, quiet_end_hour,
               hydration_enabled, stretch_enabled, eye_rest_enabled,
               mood_enabled, breathing_enabled, muted_until_unix
        FROM wellness_prefs
        WHERE user_id = $1
        "#,
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?;

    Ok(match row {
        Some(r) => yearcraft_shared::wellness::WellnessSchedulePrefs {
            enabled: r.get("enabled"),
            interval_minutes: r.get::<i32, _>("interval_minutes").max(5) as u32,
            quiet_start_hour: r.get::<i16, _>("quiet_start_hour").clamp(0, 23) as u8,
            quiet_end_hour: r.get::<i16, _>("quiet_end_hour").clamp(0, 23) as u8,
            hydration_enabled: r.get("hydration_enabled"),
            stretch_enabled: r.get("stretch_enabled"),
            eye_rest_enabled: r.get("eye_rest_enabled"),
            mood_enabled: r.get("mood_enabled"),
            breathing_enabled: r.get("breathing_enabled"),
            muted_until_unix: r.get("muted_until_unix"),
        },
        None => yearcraft_shared::wellness::WellnessSchedulePrefs::default(),
    })
}

/// Persist wellness reminder schedule & quiet hours strictly for `user_id`.
pub async fn upsert_wellness_prefs(
    pool: &PgPool,
    user_id: Uuid,
    p: &yearcraft_shared::wellness::WellnessSchedulePrefs,
) -> Result<yearcraft_shared::wellness::WellnessSchedulePrefs, sqlx::Error> {
    let r = sqlx::query(
        r#"
        INSERT INTO wellness_prefs (
            user_id, enabled, interval_minutes, quiet_start_hour, quiet_end_hour,
            hydration_enabled, stretch_enabled, eye_rest_enabled,
            mood_enabled, breathing_enabled, muted_until_unix, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, NOW())
        ON CONFLICT (user_id)
        DO UPDATE SET enabled = EXCLUDED.enabled,
                      interval_minutes = EXCLUDED.interval_minutes,
                      quiet_start_hour = EXCLUDED.quiet_start_hour,
                      quiet_end_hour = EXCLUDED.quiet_end_hour,
                      hydration_enabled = EXCLUDED.hydration_enabled,
                      stretch_enabled = EXCLUDED.stretch_enabled,
                      eye_rest_enabled = EXCLUDED.eye_rest_enabled,
                      mood_enabled = EXCLUDED.mood_enabled,
                      breathing_enabled = EXCLUDED.breathing_enabled,
                      muted_until_unix = EXCLUDED.muted_until_unix,
                      updated_at = NOW()
        RETURNING enabled, interval_minutes, quiet_start_hour, quiet_end_hour,
                  hydration_enabled, stretch_enabled, eye_rest_enabled,
                  mood_enabled, breathing_enabled, muted_until_unix
        "#,
    )
    .bind(user_id)
    .bind(p.enabled)
    .bind(p.interval_minutes.clamp(5, 240) as i32)
    .bind((p.quiet_start_hour % 24) as i16)
    .bind((p.quiet_end_hour % 24) as i16)
    .bind(p.hydration_enabled)
    .bind(p.stretch_enabled)
    .bind(p.eye_rest_enabled)
    .bind(p.mood_enabled)
    .bind(p.breathing_enabled)
    .bind(p.muted_until_unix)
    .fetch_one(pool)
    .await?;

    Ok(yearcraft_shared::wellness::WellnessSchedulePrefs {
        enabled: r.get("enabled"),
        interval_minutes: r.get::<i32, _>("interval_minutes").max(5) as u32,
        quiet_start_hour: r.get::<i16, _>("quiet_start_hour").clamp(0, 23) as u8,
        quiet_end_hour: r.get::<i16, _>("quiet_end_hour").clamp(0, 23) as u8,
        hydration_enabled: r.get("hydration_enabled"),
        stretch_enabled: r.get("stretch_enabled"),
        eye_rest_enabled: r.get("eye_rest_enabled"),
        mood_enabled: r.get("mood_enabled"),
        breathing_enabled: r.get("breathing_enabled"),
        muted_until_unix: r.get("muted_until_unix"),
    })
}

/// Record a cross-device wellness reminder acknowledgement (`completed` | `snoozed` | `dismissed`).
pub async fn log_wellness_event(
    pool: &PgPool,
    user_id: Uuid,
    kind: &str,
    action: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO wellness_reminder_events (user_id, kind, action)
        VALUES ($1, $2, $3)
        "#,
    )
    .bind(user_id)
    .bind(kind.trim())
    .bind(action.trim())
    .execute(pool)
    .await?;
    Ok(())
}

/// List recent wellness reminder events strictly scoped to `user_id`.
pub async fn list_wellness_events(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Vec<(Uuid, String, String, DateTime<Utc>)>, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT id, kind, action, created_at
        FROM wellness_reminder_events
        WHERE user_id = $1
        ORDER BY created_at DESC
        LIMIT 25
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| {
            (
                r.get("id"),
                r.get("kind"),
                r.get("action"),
                r.get("created_at"),
            )
        })
        .collect())
}

/// Register or refresh a browser Web Push subscription strictly scoped to `user_id`.
pub async fn upsert_push_subscription(
    pool: &PgPool,
    user_id: Uuid,
    endpoint: &str,
    p256dh: &str,
    auth_secret: &str,
    user_agent: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO push_subscriptions (user_id, endpoint, p256dh, auth_secret, user_agent)
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT (user_id, endpoint)
        DO UPDATE SET p256dh = EXCLUDED.p256dh,
                      auth_secret = EXCLUDED.auth_secret,
                      user_agent = EXCLUDED.user_agent
        "#,
    )
    .bind(user_id)
    .bind(endpoint.trim())
    .bind(p256dh.trim())
    .bind(auth_secret.trim())
    .bind(user_agent.trim())
    .execute(pool)
    .await?;
    Ok(())
}

/// Revoke a Web Push subscription owned by `user_id`.
pub async fn delete_push_subscription(
    pool: &PgPool,
    user_id: Uuid,
    endpoint: &str,
) -> Result<u64, sqlx::Error> {
    let res = sqlx::query("DELETE FROM push_subscriptions WHERE user_id = $1 AND endpoint = $2")
        .bind(user_id)
        .bind(endpoint.trim())
        .execute(pool)
        .await?;
    Ok(res.rows_affected())
}
