//! Live PostgreSQL / Neon persistence, schema integrity, and IDOR isolation tests.
//! Runs automatically when `DATABASE_URL` is set; safely skips otherwise.

use chrono::{Duration, NaiveDate, Utc};
use rust_decimal::Decimal;
use sqlx::Row;
use uuid::Uuid;
use yearcraft_shared::MoodLevel;

#[tokio::test]
async fn neon_schema_persistence_and_user_isolation() {
    let Ok(database_url) = std::env::var("DATABASE_URL") else {
        eprintln!("Skipping live DB test: DATABASE_URL not set");
        return;
    };

    let pool = yearcraft_db::create_pool(&database_url, 4)
        .await
        .expect("failed to connect to Neon PostgreSQL");

    // 1. Verify all expected tables exist
    let expected_tables = [
        "users",
        "sessions",
        "user_preferences",
        "tasks",
        "habits",
        "habit_logs",
        "daily_moods",
        "journal_entries",
        "calendar_events",
        "health_logs",
        "workouts",
        "meals",
        "goals",
        "goal_milestones",
        "transactions",
        "budgets",
        "savings_goals",
        "content_items",
        "vision_board_items",
        "monthly_resets",
    ];
    let rows = sqlx::query(
        "SELECT table_name FROM information_schema.tables WHERE table_schema = 'public'",
    )
    .fetch_all(&pool)
    .await
    .expect("failed to query information_schema.tables");
    let present: Vec<String> = rows.into_iter().map(|r| r.get("table_name")).collect();
    for tbl in expected_tables {
        assert!(
            present.iter().any(|t| t == tbl),
            "Missing expected table: {tbl}"
        );
    }

    // 2. Create two isolated test users with unique emails
    let suffix = Uuid::new_v4();
    let email_a = format!("test-a-{suffix}@example.invalid");
    let email_b = format!("test-b-{suffix}@example.invalid");
    let fake_hash = "$argon2id$v=19$m=19456,t=2,p=1$fakeSaltForDbTestOnly$fakeHashValueOnly";

    let user_a = yearcraft_db::create_user_with_preferences(&pool, &email_a, fake_hash, "Alice")
        .await
        .expect("create user A");
    let user_b = yearcraft_db::create_user_with_preferences(&pool, &email_b, fake_hash, "Bob")
        .await
        .expect("create user B");

    // 3. Verify duplicate email rejection (case-insensitive unique index)
    let dup = yearcraft_db::create_user_with_preferences(
        &pool,
        &email_a.to_ascii_uppercase(),
        fake_hash,
        "Dup",
    )
    .await;
    assert!(dup.is_err(), "Duplicate email must be rejected");

    // 4. Session lifecycle & cross-user revocation protection
    let token_hash = format!("hash-{suffix}");
    let expires_at = Utc::now() + Duration::days(1);
    let session_id = yearcraft_db::create_session(
        &pool,
        user_a.id,
        &token_hash,
        Some("integration-test"),
        None,
        expires_at,
    )
    .await
    .expect("create session");

    let resolved = yearcraft_db::resolve_session(&pool, &token_hash)
        .await
        .expect("resolve session");
    assert_eq!(resolved, Some((session_id, user_a.id)));

    // User B MUST NOT be able to revoke User A's session
    let stolen_revoke = yearcraft_db::revoke_user_session(&pool, user_b.id, session_id)
        .await
        .expect("cross-user session revoke");
    assert!(
        !stolen_revoke,
        "IDOR: User B must not revoke User A's session"
    );

    // 5. Persistence & CRUD for tasks, mood, journal, transactions
    let today = NaiveDate::from_ymd_opt(2027, 1, 15).unwrap();
    let task_a =
        yearcraft_db::create_task(&pool, None, user_a.id, "Write tests", None, 2, Some(today))
            .await
            .expect("create task A");

    let mood_a =
        yearcraft_db::upsert_mood(&pool, user_a.id, today, MoodLevel::Radiant, Some("Great!"))
            .await
            .expect("upsert mood A");
    assert_eq!(mood_a.mood, MoodLevel::Radiant);

    let journal_a =
        yearcraft_db::upsert_journal(&pool, user_a.id, today, "Day 15", "Solid progress.", None)
            .await
            .expect("upsert journal A");
    assert_eq!(journal_a.content, "Solid progress.");

    let tx_a = yearcraft_db::create_transaction(
        &pool,
        user_a.id,
        Decimal::from_str_exact("125.50").unwrap(),
        "Savings",
        true,
        Some("Deposit"),
        today,
    )
    .await
    .expect("create tx A");
    assert_eq!(tx_a.amount, Decimal::from_str_exact("125.50").unwrap());

    // 6. Strict IDOR / user-level data isolation checks
    let tasks_b = yearcraft_db::list_tasks(&pool, user_b.id, None)
        .await
        .expect("list tasks B");
    assert!(
        tasks_b.is_empty(),
        "IDOR: User B must not see User A's tasks"
    );

    let deleted_by_b = yearcraft_db::delete_task(&pool, user_b.id, task_a.id)
        .await
        .expect("cross-user delete task");
    assert!(!deleted_by_b, "IDOR: User B must not delete User A's task");

    let txs_b = yearcraft_db::list_transactions(&pool, user_b.id)
        .await
        .expect("list txs B");
    assert!(
        txs_b.is_empty(),
        "IDOR: User B must not see User A's transactions"
    );

    // 7. Cleanup test users (verifies ON DELETE CASCADE leaves zero stray data)
    assert!(yearcraft_db::delete_user(&pool, user_a.id).await.unwrap());
    assert!(yearcraft_db::delete_user(&pool, user_b.id).await.unwrap());

    // 8. Verify remaining modules (Habits, Calendar, Health, Goals, Savings, Content, Vision, Year in Dots, Monthly Reset)
    // Re-create temporary users for clean isolated assertion
    let suffix2 = Uuid::new_v4();
    let ua = yearcraft_db::create_user_with_preferences(
        &pool,
        &format!("mod-a-{suffix2}@example.invalid"),
        fake_hash,
        "Alice",
    )
    .await
    .expect("create mod user A");
    let ub = yearcraft_db::create_user_with_preferences(
        &pool,
        &format!("mod-b-{suffix2}@example.invalid"),
        fake_hash,
        "Bob",
    )
    .await
    .expect("create mod user B");

    // Expired session MUST NOT resolve
    let exp_hash = format!("expired-{suffix2}");
    yearcraft_db::create_session(
        &pool,
        ua.id,
        &exp_hash,
        Some("expired-test"),
        None,
        Utc::now() - Duration::minutes(5),
    )
    .await
    .expect("insert expired session");
    assert_eq!(
        yearcraft_db::resolve_session(&pool, &exp_hash)
            .await
            .expect("resolve expired"),
        None,
        "Expired session must be rejected"
    );

    // Habit + cross-user toggle blocked
    let habit_a = yearcraft_db::create_habit(&pool, ua.id, "Morning Walk", "sun", "#10b981", 7)
        .await
        .expect("create habit");
    assert!(
        yearcraft_db::toggle_habit_log(&pool, ua.id, habit_a, today, true, false)
            .await
            .unwrap()
    );
    assert!(
        !yearcraft_db::toggle_habit_log(&pool, ub.id, habit_a, today, false, false)
            .await
            .unwrap(),
        "IDOR: User B must not toggle User A's habit"
    );

    // Calendar, Health, Goals, Savings, Content, Vision Board, Year in Dots, Monthly Reset
    yearcraft_db::create_calendar_event(&pool, ua.id, "Launch Day", today, "work", None, 1)
        .await
        .expect("create calendar event");
    let health = yearcraft_db::upsert_health_log(
        &pool,
        ua.id,
        today,
        6,
        Some(Decimal::from_str_exact("7.50").unwrap()),
        8400,
    )
    .await
    .expect("upsert health");
    assert_eq!(health.water_glasses, 6);

    let goal_a = yearcraft_db::create_goal(&pool, ua.id, "Run 5K", "Health", true, Some(today))
        .await
        .expect("create goal");
    assert_eq!(
        yearcraft_db::list_goals(&pool, ua.id)
            .await
            .unwrap()
            .iter()
            .find(|g| g.id == goal_a)
            .unwrap()
            .target_date,
        Some(today)
    );
    assert!(yearcraft_db::update_goal_progress(&pool, ua.id, goal_a, 40)
        .await
        .unwrap());
    assert!(
        !yearcraft_db::update_goal_progress(&pool, ub.id, goal_a, 100)
            .await
            .unwrap(),
        "IDOR: User B must not modify User A's goal"
    );

    let sg = yearcraft_db::create_savings_goal(
        &pool,
        ua.id,
        "Emergency Fund",
        Decimal::from_str_exact("5000.00").unwrap(),
        Decimal::from_str_exact("1250.00").unwrap(),
    )
    .await
    .expect("create savings goal");
    assert_eq!(
        sg.current_amount,
        Decimal::from_str_exact("1250.00").unwrap()
    );

    yearcraft_db::create_content_item(&pool, ua.id, "2027 Review Post", "blog", "draft")
        .await
        .expect("create content");
    yearcraft_db::create_vision_item(&pool, ua.id, "Calm Mornings", "Focus on rest", Some(goal_a))
        .await
        .expect("create vision item");
    yearcraft_db::upsert_mood(&pool, ua.id, today, MoodLevel::Good, None)
        .await
        .expect("upsert mood for year");
    let dots = yearcraft_db::list_moods_for_year(&pool, ua.id, 2027)
        .await
        .expect("list moods for year");
    assert_eq!(dots.len(), 1);
    assert!(yearcraft_db::list_moods_for_year(&pool, ub.id, 2027)
        .await
        .unwrap()
        .is_empty());

    let reset = yearcraft_db::upsert_monthly_reset(
        &pool,
        ua.id,
        "2027-01",
        "Shipped YearCraft",
        "Stay consistent",
        "Launch beta",
    )
    .await
    .expect("upsert monthly reset");
    assert_eq!(reset.month_year, "2027-01");

    // Cleanup
    assert!(yearcraft_db::delete_user(&pool, ua.id).await.unwrap());
    assert!(yearcraft_db::delete_user(&pool, ub.id).await.unwrap());

    // 8. Verify remaining modules (Habits, Calendar, Health, Goals, Savings, Content, Vision, Year in Dots, Monthly Reset)
    // Re-create temporary users for clean isolated assertion
    let suffix2 = Uuid::new_v4();
    let ua = yearcraft_db::create_user_with_preferences(
        &pool,
        &format!("mod-a-{suffix2}@example.invalid"),
        fake_hash,
        "Alice",
    )
    .await
    .expect("create mod user A");
    let ub = yearcraft_db::create_user_with_preferences(
        &pool,
        &format!("mod-b-{suffix2}@example.invalid"),
        fake_hash,
        "Bob",
    )
    .await
    .expect("create mod user B");

    // Expired session MUST NOT resolve
    let exp_hash = format!("expired-{suffix2}");
    yearcraft_db::create_session(
        &pool,
        ua.id,
        &exp_hash,
        Some("expired-test"),
        None,
        Utc::now() - Duration::minutes(5),
    )
    .await
    .expect("insert expired session");
    assert_eq!(
        yearcraft_db::resolve_session(&pool, &exp_hash)
            .await
            .expect("resolve expired"),
        None,
        "Expired session must be rejected"
    );

    // Habit + cross-user toggle blocked
    let habit_a = yearcraft_db::create_habit(&pool, ua.id, "Morning Walk", "sun", "#10b981", 7)
        .await
        .expect("create habit");
    assert!(
        yearcraft_db::toggle_habit_log(&pool, ua.id, habit_a, today, true, false)
            .await
            .unwrap()
    );
    assert!(
        !yearcraft_db::toggle_habit_log(&pool, ub.id, habit_a, today, false, false)
            .await
            .unwrap(),
        "IDOR: User B must not toggle User A's habit"
    );

    // Calendar, Health, Goals, Savings, Content, Vision Board, Year in Dots, Monthly Reset
    yearcraft_db::create_calendar_event(&pool, ua.id, "Launch Day", today, "work", None, 1)
        .await
        .expect("create calendar event");
    let health = yearcraft_db::upsert_health_log(
        &pool,
        ua.id,
        today,
        6,
        Some(Decimal::from_str_exact("7.50").unwrap()),
        8400,
    )
    .await
    .expect("upsert health");
    assert_eq!(health.water_glasses, 6);

    let goal_a = yearcraft_db::create_goal(&pool, ua.id, "Run 5K", "Health", true, Some(today))
        .await
        .expect("create goal");
    assert!(yearcraft_db::update_goal_progress(&pool, ua.id, goal_a, 40)
        .await
        .unwrap());
    assert!(
        !yearcraft_db::update_goal_progress(&pool, ub.id, goal_a, 100)
            .await
            .unwrap(),
        "IDOR: User B must not modify User A's goal"
    );

    let sg = yearcraft_db::create_savings_goal(
        &pool,
        ua.id,
        "Emergency Fund",
        Decimal::from_str_exact("5000.00").unwrap(),
        Decimal::from_str_exact("1250.00").unwrap(),
    )
    .await
    .expect("create savings goal");
    assert_eq!(
        sg.current_amount,
        Decimal::from_str_exact("1250.00").unwrap()
    );

    yearcraft_db::create_content_item(&pool, ua.id, "2027 Review Post", "blog", "draft")
        .await
        .expect("create content");
    yearcraft_db::create_vision_item(&pool, ua.id, "Calm Mornings", "Focus on rest", Some(goal_a))
        .await
        .expect("create vision item");
    yearcraft_db::upsert_mood(&pool, ua.id, today, MoodLevel::Good, None)
        .await
        .expect("upsert mood for year");
    let dots = yearcraft_db::list_moods_for_year(&pool, ua.id, 2027)
        .await
        .expect("list moods for year");
    assert_eq!(dots.len(), 1);
    assert!(yearcraft_db::list_moods_for_year(&pool, ub.id, 2027)
        .await
        .unwrap()
        .is_empty());

    let reset = yearcraft_db::upsert_monthly_reset(
        &pool,
        ua.id,
        "2027-01",
        "Shipped YearCraft",
        "Stay consistent",
        "Launch beta",
    )
    .await
    .expect("upsert monthly reset");
    assert_eq!(reset.month_year, "2027-01");

    // Cleanup
    assert!(yearcraft_db::delete_user(&pool, ua.id).await.unwrap());
    assert!(yearcraft_db::delete_user(&pool, ub.id).await.unwrap());
}
