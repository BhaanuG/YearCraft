//! Axum HTTP server and Leptos SSR entrypoint for YearCraft.

pub mod api;
pub mod auth;
mod insights;
pub mod push;
pub mod security;
pub mod weather;

use api::AppState;
use axum::{
    http::{header, HeaderValue},
    middleware,
    response::IntoResponse,
    routing::{delete, get, patch, post, put},
    Json, Router,
};
use leptos::prelude::*;
use leptos_axum::{generate_route_list, LeptosRoutes};
use serde_json::json;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};
use yearcraft_web::{shell, App};

async fn wasm_bundle(pkg: std::path::PathBuf) -> impl IntoResponse {
    // `cargo-leptos` outputs `yearcraft-web.wasm`, while `HydrationScripts` requests `yearcraft-web_bg.wasm`.
    let candidates = [
        pkg.join("yearcraft-web_bg.wasm"),
        pkg.join("yearcraft-web.wasm"),
    ];
    for path in candidates {
        if let Ok(bytes) = tokio::fs::read(&path).await {
            return (
                axum::http::StatusCode::OK,
                [
                    (
                        header::CONTENT_TYPE,
                        HeaderValue::from_static("application/wasm"),
                    ),
                    (
                        header::CACHE_CONTROL,
                        HeaderValue::from_static("public, no-cache"),
                    ),
                ],
                bytes,
            )
                .into_response();
        }
    }
    axum::http::StatusCode::NOT_FOUND.into_response()
}

async fn landscape_bg() -> impl IntoResponse {
    let bytes = std::fs::read("crates/web/assets/landscape-bg.webp")
        .unwrap_or_else(|_| include_bytes!("../../web/assets/landscape-bg.webp").to_vec());
    (
        axum::http::StatusCode::OK,
        [
            (header::CONTENT_TYPE, HeaderValue::from_static("image/webp")),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=604800"),
            ),
        ],
        bytes,
    )
}

async fn web_manifest() -> impl IntoResponse {
    let manifest = r##"{
  "id": "/Home.rs",
  "name": "YearCraft",
  "short_name": "YearCraft",
  "description": "Calm personal life planner, wellness companion, and goal tracker.",
  "lang": "en",
  "start_url": "/Home.rs",
  "scope": "/",
  "display": "standalone",
  "display_override": ["standalone", "minimal-ui"],
  "orientation": "any",
  "categories": ["productivity", "lifestyle", "health", "finance"],
  "background_color": "#f7f6f2",
  "theme_color": "#2d5a43",
  "icons": [
    { "src": "/icons/icon-192.png", "sizes": "192x192", "type": "image/png", "purpose": "any" },
    { "src": "/icons/icon-512.png", "sizes": "512x512", "type": "image/png", "purpose": "any" },
    { "src": "/icons/icon-maskable-512.png", "sizes": "512x512", "type": "image/png", "purpose": "maskable" },
    { "src": "/icons/apple-touch-icon.png", "sizes": "180x180", "type": "image/png", "purpose": "any" },
    { "src": "/favicon.svg", "sizes": "any", "type": "image/svg+xml", "purpose": "any" }
  ],
  "shortcuts": [
    { "name": "Today", "short_name": "Today", "url": "/Today.rs", "icons": [{ "src": "/icons/icon-192.png", "sizes": "192x192", "type": "image/png" }] },
    { "name": "Focus Studio", "short_name": "Focus", "url": "/Focus.rs", "icons": [{ "src": "/icons/icon-192.png", "sizes": "192x192", "type": "image/png" }] },
    { "name": "Insights", "short_name": "Insights", "url": "/Insights.rs", "icons": [{ "src": "/icons/icon-192.png", "sizes": "192x192", "type": "image/png" }] },
    { "name": "Finances", "short_name": "Finances", "url": "/Finances.rs", "icons": [{ "src": "/icons/icon-192.png", "sizes": "192x192", "type": "image/png" }] }
  ]
}"##;
    (
        axum::http::StatusCode::OK,
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/manifest+json; charset=utf-8"),
            ),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=3600"),
            ),
        ],
        manifest,
    )
}

async fn pwa_icon(bytes: &'static [u8]) -> impl IntoResponse {
    (
        axum::http::StatusCode::OK,
        [
            (header::CONTENT_TYPE, HeaderValue::from_static("image/png")),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=604800"),
            ),
        ],
        bytes,
    )
}

async fn offline_page() -> impl IntoResponse {
    let html = r##"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8"/>
  <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover"/>
  <meta name="theme-color" content="#2d5a43"/>
  <title>YearCraft — Offline</title>
  <style>
    :root { color-scheme: light dark; }
    * { box-sizing: border-box; margin: 0; padding: 0; }
    body {
      min-height: 100dvh;
      display: grid;
      place-items: center;
      padding: max(24px, env(safe-area-inset-top)) max(20px, env(safe-area-inset-right)) max(24px, env(safe-area-inset-bottom)) max(20px, env(safe-area-inset-left));
      background: #f7f6f2;
      color: #1f1f1c;
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Inter, sans-serif;
      line-height: 1.5;
    }
    @media (prefers-color-scheme: dark) {
      body { background: #121210; color: #f1efe9; }
      .card { background: #1c1c18 !important; border-color: #2c2b25 !important; }
      .muted { color: #b5b2a8 !important; }
    }
    .card {
      width: 100%;
      max-width: 420px;
      background: #ffffff;
      border: 1px solid #e5e1d8;
      border-radius: 16px;
      padding: 28px 24px;
      text-align: center;
      box-shadow: 0 8px 24px rgba(24, 24, 21, 0.08);
    }
    .logo {
      width: 56px;
      height: 56px;
      border-radius: 14px;
      margin: 0 auto 14px;
      display: block;
    }
    h1 { font-size: 1.35rem; font-weight: 600; margin-bottom: 8px; }
    .muted { color: #585751; font-size: 0.92rem; margin-bottom: 18px; }
    button {
      display: inline-flex;
      align-items: center;
      justify-content: center;
      min-height: 44px;
      padding: 0 22px;
      border-radius: 10px;
      border: none;
      background: #2d5a43;
      color: #f7f6f2;
      font-size: 0.95rem;
      font-weight: 600;
      cursor: pointer;
    }
    .note { margin-top: 16px; font-size: 0.8rem; color: #585751; }
  </style>
</head>
<body>
  <main class="card">
    <img class="logo" src="/icons/icon-192.png" alt="YearCraft"/>
    <h1>You're offline</h1>
    <p class="muted">YearCraft needs an internet connection to load your synced workspace, insights, finances, and private records safely. Sensitive account data is never cached in the service worker.</p>
    <button type="button" onclick="location.reload()">Try again</button>
    <p class="note">Any active Focus timer and encrypted pending note saves already stored on this device remain preserved until you reconnect.</p>
  </main>
</body>
</html>"##;
    (
        axum::http::StatusCode::OK,
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/html; charset=utf-8"),
            ),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=3600"),
            ),
        ],
        html,
    )
}

async fn service_worker() -> impl IntoResponse {
    // Safe static-shell Service Worker: NEVER caches private /api/* or authenticated HTML responses.
    let sw = r##"const SHELL_CACHE = "yearcraft-shell-v3";
const LOCAL_MODE = false;
const LOCAL_ASSETS = ['/vault-idb.js','/vault-shell.html','/pkg/yearcraft-web.js','/pkg/yearcraft-web_bg.wasm','/pkg/yearcraft-web.css'];
const VAULT_CACHE = 'yearcraft-local-shell-v1';
const STATIC_ASSETS = [
  "/fonts/inter-latin-wght-normal.woff2",
  "/fonts/newsreader-latin-standard-normal.woff2",
  "/fonts/newsreader-latin-standard-italic.woff2",
  "/fonts/space-grotesk-latin-wght-normal.woff2",
  "/offline.html",
  "/favicon.svg",
  "/manifest.webmanifest",
  "/icons/icon-192.png",
  "/icons/icon-512.png",
  "/icons/icon-maskable-512.png",
  "/icons/apple-touch-icon.png",
  "/pkg/yearcraft-web.css",
  "/assets/landscape-bg.webp"
];

self.addEventListener("install", (event) => {
  if (LOCAL_MODE) {
    event.waitUntil(caches.open(VAULT_CACHE).then(cache=>cache.addAll(
      LOCAL_ASSETS.map(url=>new Request(url,{credentials:'omit',cache:'reload',redirect:'error'}))
    )));
  }
  event.waitUntil(
    caches.open(SHELL_CACHE).then((c) => c.addAll(STATIC_ASSETS)).catch(() => {})
  );
  // Non-disruptive update: wait until user approves reload via SKIP_WAITING.
});

self.addEventListener("message", (event) => {
  if (event.data && event.data.type === "SKIP_WAITING") {
    self.skipWaiting();
  }
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches.keys().then((keys) =>
      Promise.all(keys.filter(k=> (k.startsWith('yearcraft-shell-') && k!==SHELL_CACHE) ||
        (k.startsWith('yearcraft-local-shell-') && (!LOCAL_MODE || k!==VAULT_CACHE))).map(k=>caches.delete(k)))
    )
  );
  self.clients.claim();
});

self.addEventListener("fetch", (event) => {
  const req = event.request;
  const url = new URL(req.url);
  if (req.method !== "GET" || url.origin !== self.location.origin || url.pathname.startsWith("/api/")) {
    return;
  }
  // Navigation requests: always network-first (never cache authenticated HTML), fall back to branded offline shell.
  if (req.mode === "navigate") {
    event.respondWith(
      fetch(req).catch(() => caches.match(LOCAL_MODE ? "/vault-shell.html" : "/offline.html"))
    );
    return;
  }
  if (LOCAL_MODE && LOCAL_ASSETS.includes(url.pathname) && !url.search) {
    event.respondWith(fetch(req).catch(()=>caches.open(VAULT_CACHE).then(c=>c.match(url.pathname))));
    return;
  }
  // Always fetch CSS network-first so UI updates show up immediately; cache fallback for offline.
  if (url.pathname === "/pkg/yearcraft-web.css") {
    event.respondWith(
      fetch(req).then((res) => {
        if (res.ok) {
          const copy = res.clone();
          caches.open(SHELL_CACHE).then((c) => c.put(req, copy));
        }
        return res;
      }).catch(() => caches.match(req))
    );
    return;
  }
  if (STATIC_ASSETS.includes(url.pathname)) {
    event.respondWith(
      caches.match(req).then((cached) => cached || fetch(req).then((res) => {
        if (res.ok) {
          const copy = res.clone();
          caches.open(SHELL_CACHE).then((c) => c.put(req, copy));
        }
        return res;
      }))
    );
  }
});

self.addEventListener("push", (event) => {
  let data = { title: "YearCraft · Check-in", body: "Time for a gentle check-in.", url: "/Health.rs" };
  try {
    if (event.data) data = Object.assign(data, event.data.json());
  } catch (_) {}
  const safeUrl = (typeof data.url === "string" && data.url.startsWith("/") && !data.url.startsWith("//"))
    ? data.url
    : "/Health.rs";
  event.waitUntil(
    self.registration.showNotification(data.title, {
      body: data.body,
      icon: "/icons/icon-192.png",
      badge: "/icons/icon-192.png",
      data: { url: safeUrl }
    })
  );
});

self.addEventListener("notificationclick", (event) => {
  event.notification.close();
  const raw = (event.notification.data && event.notification.data.url) || "/Health.rs";
  const target = (typeof raw === "string" && raw.startsWith("/") && !raw.startsWith("//"))
    ? raw
    : "/Health.rs";
  event.waitUntil(
    self.clients.matchAll({ type: "window", includeUncontrolled: true }).then((list) => {
      for (const client of list) {
        if ("focus" in client) {
          client.focus();
          if ("navigate" in client) client.navigate(target);
          return;
        }
      }
      return self.clients.openWindow(target);
    })
  );
});
"##;
    (
        axum::http::StatusCode::OK,
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/javascript; charset=utf-8"),
            ),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("no-cache, no-store, must-revalidate"),
            ),
        ],
        sw.replace(
            "const LOCAL_MODE = false;",
            if security::auth_only_mode() {
                "const LOCAL_MODE = true;"
            } else {
                "const LOCAL_MODE = false;"
            },
        ),
    )
}

async fn favicon() -> impl IntoResponse {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><rect width="32" height="32" rx="8" fill="#2d5a43"/><path d="M5 23l6.5-11 4.5 6.5 3.5-5.5L27 23" fill="none" stroke="#f7f6f2" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/></svg>"##;
    (
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("image/svg+xml"),
            ),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=86400"),
            ),
        ],
        svg,
    )
}

async fn stylesheet() -> impl IntoResponse {
    // In local development, read from disk so CSS changes appear on refresh without rebuilding.
    let css = std::fs::read_to_string("crates/web/style/main.css")
        .unwrap_or_else(|_| include_str!("../../web/style/main.css").to_string());
    (
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/css; charset=utf-8"),
            ),
            (header::CACHE_CONTROL, HeaderValue::from_static("no-cache")),
        ],
        css,
    )
}

async fn health_check(
    axum::extract::State(state): axum::extract::State<AppState>,
) -> Json<serde_json::Value> {
    let db_status = if state.pool.is_some() {
        "configured"
    } else {
        "unconfigured"
    };
    Json(json!({
        "status": "ok",
        "service": "yearcraft-server",
        "database": db_status
    }))
}

async fn readiness(
    axum::extract::State(state): axum::extract::State<AppState>,
) -> axum::http::StatusCode {
    let Some(pool) = state.pool else {
        return axum::http::StatusCode::SERVICE_UNAVAILABLE;
    };
    match tokio::time::timeout(
        std::time::Duration::from_secs(2),
        sqlx::query("SELECT 1 FROM users LIMIT 0").execute(&pool),
    )
    .await
    {
        Ok(Ok(_)) => axum::http::StatusCode::NO_CONTENT,
        _ => axum::http::StatusCode::SERVICE_UNAVAILABLE,
    }
}

#[tokio::main]
async fn main() {
    let _ = dotenvy::dotenv();

    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,sqlx=warn,tower_http=warn".into()),
        )
        .with(
            tracing_subscriber::fmt::layer()
                .json()
                .with_current_span(false)
                .with_span_list(false),
        )
        .init();

    let migrate_only = std::env::args().any(|a| a == "--migrate-only");
    if migrate_only {
        let migration_url = std::env::var("DATABASE_URL_UNPOOLED")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .or_else(|| std::env::var("DATABASE_URL").ok())
            .filter(|v| !v.trim().is_empty())
            .expect("DATABASE_URL_UNPOOLED or DATABASE_URL required for --migrate-only");
        let mig_pool = yearcraft_db::create_pool(&migration_url, 2)
            .await
            .expect("Could not connect to migration database");
        yearcraft_db::run_migrations(&mig_pool)
            .await
            .expect("Database migration failed");
        let applied: i64 =
            sqlx::query_scalar("SELECT count(*) FROM _sqlx_migrations WHERE success = true")
                .fetch_one(&mig_pool)
                .await
                .expect("Could not verify _sqlx_migrations");
        mig_pool.close().await;
        tracing::info!(applied, "PostgreSQL migrations completed and verified.");
        return;
    }

    let production = security::production();
    if production {
        assert!(
            security::secure_origin(&std::env::var("APP_URL").unwrap_or_default()),
            "APP_URL must be a canonical HTTPS origin"
        );
        if let Ok(origins) = std::env::var("CORS_ALLOWED_ORIGINS") {
            assert!(
                origins
                    .split(',')
                    .all(|s| security::secure_origin(s.trim())),
                "Only canonical HTTPS origins are allowed"
            );
        }
    }
    let cookie_secure = production
        || std::env::var("COOKIE_SECURE")
            .map(|v| v.eq_ignore_ascii_case("true"))
            .unwrap_or(false);

    let run_migrations_on_startup = std::env::var("RUN_MIGRATIONS_ON_STARTUP")
        .ok()
        .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "true" | "1" | "yes"))
        .unwrap_or(!production);

    let pool = match std::env::var("DATABASE_URL") {
        Ok(url) if !url.trim().is_empty() => {
            let max_conn = std::env::var("DATABASE_MAX_CONNECTIONS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(10);

            if run_migrations_on_startup {
                // Dev/CI explicit opt-in: use direct (unpooled) connection for DDL migrations when provided.
                let migration_url = std::env::var("DATABASE_URL_UNPOOLED")
                    .ok()
                    .filter(|v| !v.trim().is_empty())
                    .unwrap_or_else(|| url.clone());

                match yearcraft_db::create_pool(&migration_url, 2).await {
                    Ok(mig_pool) => {
                        if let Err(err) = yearcraft_db::run_migrations(&mig_pool).await {
                            tracing::error!("Database migration failed: {err}");
                            panic!("aborting startup due to failed migration");
                        }
                        mig_pool.close().await;
                        tracing::info!("PostgreSQL migrations verified.");
                    }
                    Err(err) => {
                        if production {
                            panic!("Migration database unavailable")
                        }
                        tracing::warn!("Could not connect to PostgreSQL for migrations: {err}");
                    }
                }
            }

            match yearcraft_db::create_pool(&url, max_conn).await {
                Ok(p) => {
                    if production && !run_migrations_on_startup {
                        // Least-privilege runtime verification: read-only check that schema is migrated.
                        let applied: i64 = sqlx::query_scalar(
                            "SELECT count(*) FROM _sqlx_migrations WHERE success = true",
                        )
                        .fetch_one(&p)
                        .await
                        .expect("Schema verification failed; run `yearcraft-server --migrate-only` with DATABASE_URL_UNPOOLED first");
                        assert!(
                            applied >= 39,
                            "Expected at least 39 applied migrations, found {applied}; run `yearcraft-server --migrate-only` first"
                        );
                        tracing::info!(
                            applied,
                            "Verified applied schema migrations using least-privilege runtime pool."
                        );
                    }
                    tracing::info!("PostgreSQL pooled runtime connection ready.");
                    Some(p)
                }
                Err(err) => {
                    tracing::warn!("Could not connect to PostgreSQL runtime pool: {err}");
                    None
                }
            }
        }
        _ => {
            tracing::warn!("DATABASE_URL not set; running without database persistence.");
            None
        }
    };

    assert!(!production || pool.is_some(), "Runtime database required");
    let auth_only = security::auth_only_mode();
    if auth_only {
        tracing::info!(
            "AUTH_ONLY_MODE=true — background Personal Intelligence worker and wellness scheduler disabled."
        );
    } else if let Some(db) = pool.clone() {
        tokio::spawn(insights::worker(db.clone()));
        push::spawn_wellness_scheduler(db);
    }
    let api_state = AppState {
        pool,
        cookie_secure,
        weather_cache: weather::WeatherCache::new(),
    };

    let api_router = Router::new()
        .route("/api/health", get(health_check))
        .route("/healthz", get(health_check))
        .route("/readyz", get(readiness))
        .route("/api/auth/register", post(api::register))
        .route("/api/auth/login", post(api::login))
        .route("/api/auth/logout", post(api::logout))
        .route("/api/auth/me", get(api::me))
        .route("/api/auth/oauth/:provider", get(api::oauth_start))
        .route("/api/auth/sessions", get(api::list_sessions))
        .route("/api/auth/sessions/:id", delete(api::revoke_session))
        .route("/api/preferences", put(api::update_preferences))
        .route(
            "/api/preferences/locale",
            get(api::get_locale_prefs).put(api::update_locale_prefs),
        )
        .route(
            "/api/preferences/environment",
            get(api::get_environment_prefs).put(api::update_environment_prefs),
        )
        .route(
            "/api/preferences/targets",
            get(api::get_personal_targets).put(api::update_personal_targets),
        )
        .route(
            "/api/wellness/prefs",
            get(api::get_wellness_prefs).put(api::update_wellness_prefs),
        )
        .route(
            "/api/wellness/events",
            get(api::list_wellness_events).post(api::create_wellness_event),
        )
        .route(
            "/api/push/subscribe",
            post(api::subscribe_push).delete(api::unsubscribe_push),
        )
        .route("/api/push/vapid-public-key", get(api::vapid_public_key))
        .route("/api/push/test", post(api::send_test_push))
        .route("/api/environment/weather", get(api::get_weather))
        .route("/api/environment/geocode", get(api::geocode_city))
        .route("/api/intelligence/history", get(api::get_history))
        .route("/api/intelligence/predictions", get(api::get_predictions))
        .route(
            "/api/intelligence/recommendations",
            get(api::get_recommendations),
        )
        .route(
            "/api/intelligence/feedback",
            put(api::submit_recommendation_feedback).delete(api::reset_recommendation_feedback),
        )
        .route(
            "/api/intelligence/preferences",
            get(api::get_intelligence_prefs).put(api::update_intelligence_prefs),
        )
        .route(
            "/api/intelligence/simulate-savings",
            post(api::simulate_savings),
        )
        .route(
            "/api/focus-sessions",
            get(api::list_focus_sessions).post(api::create_focus_session),
        )
        .route("/api/focus-sessions/:id", delete(api::delete_focus_session))
        .route(
            "/api/dashboard",
            get(api::dashboard).put(api::configure_home),
        )
        .route("/api/account/export", get(api::export_account_data))
        .route("/api/account", delete(api::delete_account))
        .route("/api/cash", get(api::cash_book).put(api::change_cash))
        .route("/api/goal-links", get(api::goal_links).put(api::save_links))
        .route("/api/study", get(api::study_queue).put(api::change_study))
        .route("/api/projects", get(api::projects).put(api::save_project))
        .route("/api/search", post(api::search_records))
        .route("/api/occasions", post(api::occasion))
        .route("/api/calendar/export.ics", get(api::calendar_file))
        .route("/api/calendar/import", post(api::import_calendar))
        .route("/api/books", get(api::books).put(api::save_book))
        .route("/api/balance", get(api::balance).put(api::save_balance))
        .route(
            "/api/day-plan",
            get(api::day_plan).put(api::change_day_plan),
        )
        .route("/api/planning", get(api::planning).put(api::change_plan))
        .route(
            "/api/preferences/custom-targets",
            get(api::get_custom_targets).put(api::save_custom_targets),
        )
        .route("/api/tasks", get(api::list_tasks).post(api::create_task))
        .route(
            "/api/tasks/:id",
            patch(api::update_task).delete(api::delete_task),
        )
        .route("/api/habits", get(api::list_habits).post(api::create_habit))
        .route("/api/habits/:id/routine", put(api::plan_habit))
        .route("/api/habits/:id/toggle", put(api::toggle_habit))
        .route("/api/habits/:id", delete(api::delete_habit))
        .route(
            "/api/notes",
            get(api::notes).put(api::save_note).post(api::note_page),
        )
        .route("/api/notes/:id/history", get(api::note_history))
        .route("/api/journal/history", get(api::journal_history))
        .route("/api/mood", get(api::list_moods).put(api::upsert_mood))
        .route(
            "/api/journal",
            get(api::get_journal).put(api::upsert_journal),
        )
        .route(
            "/api/calendar/events",
            get(api::list_calendar_events).post(api::create_calendar_event),
        )
        .route(
            "/api/calendar/events/:id",
            delete(api::delete_calendar_event).patch(api::move_event),
        )
        .route(
            "/api/health-logs",
            get(api::get_health_log).put(api::upsert_health_log),
        )
        .route("/api/health-logs/water", put(api::upsert_water))
        .route("/api/wellness/erase", post(api::erase_wellness))
        .route(
            "/api/workouts",
            get(api::list_workouts).post(api::create_workout),
        )
        .route("/api/workouts/:id", delete(api::delete_workout))
        .route("/api/meals", get(api::list_meals).post(api::create_meal))
        .route(
            "/api/meals/:id",
            patch(api::toggle_meal).delete(api::delete_meal),
        )
        .route("/api/goals", get(api::list_goals).post(api::create_goal))
        .route("/api/goals/:id", delete(api::delete_goal))
        .route("/api/goals/:id/progress", patch(api::update_goal_progress))
        .route("/api/goals/:id/milestones", post(api::create_milestone))
        .route(
            "/api/goals/milestones/:id",
            patch(api::toggle_milestone).delete(api::delete_milestone),
        )
        .route("/api/finances/summary", get(api::finance_summary))
        .route("/api/finances/import", post(api::import_ledger))
        .route("/api/finances/export.csv", get(api::export_finances_csv))
        .route(
            "/api/finances/transactions",
            get(api::list_transactions).post(api::create_transaction),
        )
        .route(
            "/api/finances/transactions/:id",
            delete(api::delete_transaction),
        )
        .route(
            "/api/finances/savings-goals",
            get(api::list_savings_goals).put(api::upsert_savings_goal),
        )
        .route(
            "/api/content",
            get(api::list_content_items).post(api::create_content_item),
        )
        .route(
            "/api/content/:id",
            patch(api::update_content_status).delete(api::delete_content_item),
        )
        .route(
            "/api/vision-board",
            get(api::list_vision_items).post(api::create_vision_item),
        )
        .route(
            "/api/vision-board/:id",
            delete(api::delete_vision_item).patch(api::link_vision),
        )
        .route(
            "/api/monthly-resets",
            get(api::list_monthly_resets).put(api::upsert_monthly_reset),
        )
        .route("/api/monthly-resets/summary", get(api::monthly_summary))
        .with_state(api_state);

    let mut leptos_options = match get_configuration(Some("Cargo.toml")) {
        Ok(conf) => conf.leptos_options,
        Err(_) => LeptosOptions::builder()
            .output_name("yearcraft-web")
            .site_addr(
                "127.0.0.1:3000"
                    .parse::<std::net::SocketAddr>()
                    .expect("valid default addr"),
            )
            .site_root("target/site")
            .site_pkg_dir("pkg")
            .build(),
    };
    // Support Windows CARGO_TARGET_DIR outside the repo when running `cargo run` directly.
    if !std::path::Path::new(&*leptos_options.site_root)
        .join("pkg")
        .exists()
    {
        if let Ok(target_dir) = std::env::var("CARGO_TARGET_DIR") {
            let candidate = std::path::PathBuf::from(target_dir).join("site");
            if candidate.join("pkg").exists() {
                leptos_options.site_root = candidate.to_string_lossy().into_owned().into();
            }
        }
    }
    // Support Windows CARGO_TARGET_DIR outside the repo when running `cargo run` directly.
    if !std::path::Path::new(&*leptos_options.site_root)
        .join("pkg")
        .exists()
    {
        if let Ok(target_dir) = std::env::var("CARGO_TARGET_DIR") {
            let candidate = std::path::PathBuf::from(target_dir).join("site");
            if candidate.join("pkg").exists() {
                leptos_options.site_root = candidate.to_string_lossy().into_owned().into();
            }
        }
    }
    if production {
        if let Ok(root) = std::env::var("LEPTOS_SITE_ROOT") {
            leptos_options.site_root = root.into();
        }
        let port = std::env::var("PORT")
            .unwrap_or_else(|_| "3000".into())
            .parse::<std::num::NonZeroU16>()
            .expect("Invalid PORT");
        leptos_options.site_addr = ([0, 0, 0, 0], port.get()).into();
    }
    let pkg = std::path::Path::new(&*leptos_options.site_root).join("pkg");
    if production {
        assert!(
            pkg.join("yearcraft-web.js").is_file()
                && (pkg.join("yearcraft-web_bg.wasm").is_file()
                    || pkg.join("yearcraft-web.wasm").is_file()),
            "Missing hydration artifacts"
        );
    }
    let addr = leptos_options.site_addr;
    let routes = generate_route_list(App);

    let rate_limiter = security::RateLimiter::new(20, std::time::Duration::from_secs(60));

    let app = Router::new()
        .route("/assets/landscape-bg.webp", get(landscape_bg))
        .route(
            "/fonts/inter-latin-wght-normal.woff2",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "font/woff2")],
                    include_bytes!("../../web/assets/fonts/inter-latin-wght-normal.woff2")
                        .as_slice(),
                )
            }),
        )
        .route(
            "/fonts/newsreader-latin-standard-normal.woff2",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "font/woff2")],
                    include_bytes!("../../web/assets/fonts/newsreader-latin-standard-normal.woff2")
                        .as_slice(),
                )
            }),
        )
        .route(
            "/fonts/newsreader-latin-standard-italic.woff2",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "font/woff2")],
                    include_bytes!("../../web/assets/fonts/newsreader-latin-standard-italic.woff2")
                        .as_slice(),
                )
            }),
        )
        .route(
            "/fonts/space-grotesk-latin-wght-normal.woff2",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "font/woff2")],
                    include_bytes!("../../web/assets/fonts/space-grotesk-latin-wght-normal.woff2")
                        .as_slice(),
                )
            }),
        )
        .route("/manifest.webmanifest", get(web_manifest))
        .route("/offline.html", get(offline_page))
        .route(
            "/vault-shell.html",
            get(|| async { axum::response::Html(include_str!("../../web/src/local_shell.html")) }),
        )
        .route(
            "/vault-idb.js",
            get(|| async {
                (
                    [(
                        header::CONTENT_TYPE,
                        "application/javascript; charset=utf-8",
                    )],
                    include_str!("../../web/src/vault_idb.js"),
                )
            }),
        )
        .route("/sw.js", get(service_worker))
        .route(
            "/icons/icon-192.png",
            get(|| pwa_icon(include_bytes!("../assets/icons/icon-192.png"))),
        )
        .route(
            "/icons/icon-512.png",
            get(|| pwa_icon(include_bytes!("../assets/icons/icon-512.png"))),
        )
        .route(
            "/icons/icon-maskable-512.png",
            get(|| pwa_icon(include_bytes!("../assets/icons/icon-maskable-512.png"))),
        )
        .route(
            "/icons/apple-touch-icon.png",
            get(|| pwa_icon(include_bytes!("../assets/icons/apple-touch-icon.png"))),
        )
        .route("/favicon.svg", get(favicon))
        .route("/favicon.ico", get(favicon))
        .route("/pkg/yearcraft-web.css", get(stylesheet))
        .route(
            "/pkg/yearcraft-web_bg.wasm",
            get(move || wasm_bundle(pkg.clone())),
        )
        .merge(api_router)
        .leptos_routes(&leptos_options, routes, {
            let leptos_options = leptos_options.clone();
            move || shell(leptos_options.clone())
        })
        .fallback(leptos_axum::file_and_error_handler(shell))
        .with_state(leptos_options)
        .layer(middleware::from_fn_with_state(
            rate_limiter,
            security::auth_rate_limit,
        ))
        .layer(middleware::from_fn(security::csrf_origin_check))
        .layer(middleware::from_fn(security::auth_only_gate))
        .layer(middleware::from_fn(security::private_staging_gate))
        .layer(middleware::from_fn(security::security_headers));

    tracing::info!("YearCraft listening on http://{}", &addr);
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("failed to bind TCP listener");
    axum::serve(listener, app.into_make_service())
        .await
        .expect("server error");
}
mod cash;
mod decision;
mod ical;
mod ledger;
mod planning;
mod schedule;
mod study;
