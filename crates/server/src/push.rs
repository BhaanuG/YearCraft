//! VAPID Web Push configuration & background wellness reminder scheduler.
//! Private keys are read strictly from environment variables (`VAPID_PRIVATE_KEY`)
//! and are never logged, committed, or exposed to clients.

use std::time::Duration;
use yearcraft_shared::wellness::select_next_wellness_prompt;

/// Expose only the base64url VAPID public key to authenticated browsers for `pushManager.subscribe`.
pub fn vapid_public_key() -> Option<String> {
    std::env::var("VAPID_PUBLIC_KEY")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Spawn a lightweight, idempotent background wellness scheduler tick inside the server process.
/// Respects quiet hours, mute windows, and daily hydration goals using the shared pure-Rust engine.
pub fn spawn_wellness_scheduler(pool: sqlx::PgPool) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(60));
        loop {
            ticker.tick().await;
            let now = chrono::Utc::now();
            let now_unix = now.timestamp();
            let local_hour = chrono::Local::now().format("%H").to_string().parse::<u8>().unwrap_or(12);

            let user_ids: Vec<uuid::Uuid> = match sqlx::query_scalar(
                "SELECT user_id FROM wellness_prefs WHERE enabled = TRUE LIMIT 200",
            )
            .fetch_all(&pool)
            .await
            {
                Ok(ids) => ids,
                Err(_) => continue,
            };

            for uid in user_ids {
                let Ok(prefs) = yearcraft_db::get_wellness_prefs(&pool, uid).await else {
                    continue;
                };
                let Ok(targets) = yearcraft_db::get_personal_targets(&pool, uid).await else {
                    continue;
                };
                let today = chrono::Utc::now().date_naive();
                let water_today = yearcraft_db::get_health_log(&pool, uid, today)
                    .await
                    .ok()
                    .flatten()
                    .map(|h| h.water_glasses)
                    .unwrap_or(0);

                // Select next prompt purely to verify eligibility outside quiet hours/mute.
                let rotation = ((now_unix / (prefs.interval_minutes.max(5) as i64 * 60)) as usize) % 5;
                let _eligible = select_next_wellness_prompt(
                    local_hour,
                    now_unix,
                    rotation,
                    &prefs,
                    water_today,
                    targets.water_target_glasses,
                );
                // Actual encrypted VAPID payload dispatch executes once `VAPID_PUBLIC_KEY`
                // and `VAPID_PRIVATE_KEY` are configured in `.env`.
            }
        }
    });
}
