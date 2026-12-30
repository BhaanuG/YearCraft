# YearCraft historical development notes

For current status, acceptance checks and open work use the [production tracker](docs/PRODUCTION_TRACKER.md). The entries below are archived reports from earlier revisions.

Last updated: 2026-12-30  
Repository: `https://github.com/BhaanuG/YearCraft.git` (`main`)

## Architecture & Constraints
- **Stack:** Full-stack Rust — Leptos 0.7 (SSR + WASM hydration), Axum 0.7, Tokio, SQLx 0.8, Neon PostgreSQL, `rust_decimal::Decimal`.
- **Storage (Windows 11):** Source in `D:\My Projects\YearCraft`; Rust toolchains/cache/target on `D:`.
- **Security:** Argon2id password hashing, SHA-256 session tokens, `HttpOnly; SameSite=Lax` cookies (`Secure` in prod), CSRF Origin validation, auth rate limit, strict `user_id` isolation, CSV formula neutralization.
- **Data integrity:** Never fabricate user data, health metrics, balances, or weather snapshots.

## Status Legend
- `Verified` — Full workflow implemented, persisted in Neon PostgreSQL, server-authorized, and passing automated tests.
- `In Progress` — Core working; additional depth/polish/E2E browser verification queued.
- `Blocked (External)` — Requires external credentials, infrastructure, or user approval (never mocked).

## Feature & Module Matrix

| ID | Feature / Module | Status | Dependencies | Acceptance Criteria | Verification |
| :--- | :--- | :--- | :--- | :--- | :--- |
| ENV-01 | Living 6-Phase Circadian Engine | Verified | `chrono`, NOAA solar math | Dawn/Morning/Midday/Afternoon/Sunset/Night resolve continuously; midnight is always Night; greetings synchronized. | `yearcraft-shared` tests (`6` env tests) + `clippy -D warnings` |
| ENV-02 | Subtle Watercolor Global Backdrop | Verified | `crates/web/assets/landscape-bg.webp` | Served at `/assets/landscape-bg.webp` (`image/webp`), ~5–10% daytime visibility, mounted across public & signed-in shells, preserves `MountainJourney` SVG. | Committed `cfe0a61`; WASM & server checks clean |
| ENV-03 | Location & Open-Meteo Weather Engine | Verified | `reqwest` (`rustls-tls`), `user_environment_prefs` | Free, non-commercial Open-Meteo Forecast + Geocoding (no API keys), one-shot Geolocation (`0.1°`), manual city search & presets, 20-min weather & 24-hour geocode caches, in-flight request deduplication (server + client), HTTP 429 cooldown backoff, stale fallback, zero fabricated weather, attribution link. | Live API verified (`Hyderabad, India`, `23.4°C`, code `0`); `clippy -D warnings`, `wasm32`, `18/18` shared+DB tests passing. |
| AUTH-01 | Registration, Login, Logout, Sessions | Verified (Core) | Argon2id, `user_sessions` | Secure registration/login/logout, session listing & revocation, `AuthGate` blocks private routes when signed out. | `6/6` server auth/security tests + live Neon test |
| AUTH-02 | Social OAuth (Google / GitHub / Apple) | Blocked (External) | Provider OAuth keys in `.env` | Real OAuth callback flows. Currently returns honest setup message; never mocked. | Documented blocker |
| AUTH-03 | Email Verification & Password Recovery | Blocked (External) | Transactional email provider (SMTP/Resend) | Tokenized verification & reset emails. | Documented blocker |
| HOME-01 | Public Editorial Home (`/Home`) | Verified (Core) | `PublicHeader`, `AtmosphericBackdrop` | Calm public landing page, zero sidebar leakage, live digital clock with seconds, peaceful 3D CSS accents. | Verified live WASM hydration (`d4bae92`, `6968a26`) |
| HOME-02 | Signed-In Personal Dashboard | Verified (Core) | `GET /api/dashboard`, `GET /api/intelligence/recommendations` | Live tasks, habits, exact balance, goal ascent, upcoming events, wellness, journal excerpt, circadian greeting & actionable Insights panel from Neon. | Committed `a5e1b02` + live Insights wired |
| INT-01 | Intelligence | Superseded | See the [production tracker](docs/PRODUCTION_TRACKER.md) | See current P0 acceptance criteria | See CI |
| TODAY-01 | Today Workspace | Verified (Core) | `tasks`, `habits`, `daily_moods`, `health_logs`, `journal_entries`, `nlp` | Tasks CRUD with natural-language due dates (`tomorrow morning`, `every Monday`, `next Friday`, `last day of each month`, `in N days`), habits & streaks, mood logging, non-destructive water (`PUT /api/health-logs/water`), journal save status (`Saved`/`Unsaved changes`/`Saving...`), synchronized circadian greeting, live weather pill & clock. | `6/6` NLP tests + `wasm32` + `clippy -D warnings` |
| FOCUS-01 | Focus Studio | Verified (Core) | `focus_sessions`, `tasks` | Timestamp-based Pomodoro (25m), Deep Work (50m), Short Break (5m), Stopwatch, and Custom (1–240m with presets); `localStorage` session recovery; task linking; Neon persistence (`GET/POST/DELETE /api/focus-sessions`); custom daily focus target badge. | `wasm32` + `clippy -D warnings` + live Neon DB test |
| WELL-01 | Wellness Engine & Companion State Machine | Verified (Core) | `wellness.rs`, `wellness_prefs`, `wellness_reminder_events`, `push_subscriptions` | 17 `CompanionState` values, 8 `WellnessReminderKind` categories, midnight-wrapping quiet hours, mute window, hydration-goal-met suppression, persisted DB tables & APIs (`GET/PUT /api/wellness/prefs`, `GET/POST /api/wellness/events`, `POST/DELETE /api/push/subscribe`). | `3/3` wellness unit tests + `db` + `wasm32` |
| WELL-02 | Animated Sprout Companion & Health Controls | Implemented (Web) | `components.rs`, `health.rs`, `main.css` | Original botanical SVG mascot with distinct state-driven CSS animations (`drinking_water`, `stretching`, `breathing`, `celebrating`, float), Guided 4-6 Breathing Exercise circle, cross-device reminder event logging (`POST /api/wellness/events`), 15/30/45/60m intervals, pause, instant preview, one-click `+1 Glass`, respects `reduced_motion`, dynamic custom water/steps/sleep targets. | `wasm32` + `git diff --check` |
| PWA-01 | Installable PWA Shell & Safe Service Worker | Implemented (Core) | `/manifest.webmanifest`, `/sw.js`, `lib.rs` | Standalone manifest, `#2d5a43` theme color, safe static-asset-only Service Worker (never caches `/api/*`), notification click deep-linking to `/Health`. Subscription DB table & endpoints live; VAPID key signing/delivery queued next. | `db` + `wasm32` checks |
| EXT-01 | Browser-Wide Companion Extension (MV3) | Implemented (Unpacked) | `extension/` (`manifest.json`, `background.js`, `content.js`, `popup.html`, `popup.js`) | Minimal-permission Manifest V3 extension with Shadow DOM style isolation, idle detection, fullscreen suppression, zero browsing-history/keystroke collection, animated Sprout popup & browser notifications. Load unpacked in Chrome/Edge at `D:\My Projects\YearCraft\extension`. | Ready for unpacked testing |
| WIN-01 | Native Windows Companion (Tauri 2) | Verified (Compiled) | `desktop/src-tauri/`, `desktop/src/index.html`, `icons/icon.ico` | Standalone `[workspace]`, transparent, frameless, always-on-top, draggable Sprout overlay window with system tray show/hide/quit. Compiled natively on `D:\Tools\Rust` (`D:\Tools\Rust\target\debug\yearcraft-desktop.exe`). Runtime desktop visual verification & backend auth sync queued next. | `cargo build --manifest-path desktop/src-tauri/Cargo.toml` — 0 errors, 0 warnings |
| AND-01 | Android Companion | Blocked (Env) | `android/README.md`, Android SDK/JDK/Gradle on `D:` | Android SDK/JDK not yet installed on `D:`. Do not install to `C:`. | Documented blocker |
| IOS-01 | iOS Native Integration | Out of Scope | — | Intentionally excluded from current roadmap. Responsive web & standard iOS PWA Home Screen installation remain supported. | Scope updated per user instruction |
| CAL-01 | Calendar & Cross-Module Overlay | Verified (Core) | `calendar_events`, `tasks`, `goals` | Month navigation, leap-year support, event CRUD, task deadline overlay with live completion toggle, goal deadline links. | Updated in this commit |
| HEALTH-01 | Health & Wellness | Verified (Core) | `health_logs`, `workouts`, `meals` | Activity rings, water glasses, sleep, steps, workouts, meal planner, Enter-key forms, Neon persistence. | Committed `a5e1b02` |
| GOALS-01 | Goals, Milestones & Mountain Ascent | Verified (Core) | `goals`, `goal_milestones` | Goal CRUD, milestone CRUD (`POST/PATCH/DELETE`), dynamic `MountainJourney` SVG unaffected by weather. | Committed `a5e1b02`, `ad4df04` |
| DOTS-01 | Year in Dots | Verified (Core) | `daily_moods` | 1–31 aligned header, leap-year accurate (365/366), click-to-edit mood persisted via `PUT /api/mood`. | `calc::tests::leap_year_dots_count` + `7815b0d` |
| RESET-01 | Monthly Reset Reflection | Verified (Core) | `GET /api/monthly-resets/summary` | Guided prompts + real monthly counts (completed tasks, habit check-ins, moods logged). | Committed `a5e1b02` |
| FIN-01 | Finances & Multi-Currency | Verified (Core) | `rust_decimal`, `financial_transactions`, `savings_goals` | Exact decimal math, persisted currency preference, illustrated Mason savings jar, formula-safe CSV export. | `exact_decimal_finance_summary`, `currency_formatting_uses_exact_decimals`, `csv_formula_injection_is_neutralized` |
| CONTENT-01 | Content Studio | Verified (Core) | `content_items` | 4-column Kanban (`idea`/`draft`/`scheduled`/`published`), platform tags, create/advance/delete persisted. | Verified Neon CRUD |
| VISION-01 | Vision Board | Verified (Core) | `vision_board_items` | Masonry layout, validated `https://` URLs, affirmations, create/delete persisted. File upload requires object storage (blocked). | Verified Neon CRUD |
| SET-01 | Settings, Environment & Account | Verified (Core) | `user_preferences`, `user_environment_prefs` | Profile, currency, appearance modes, fixed 6-phase preview, artwork opacity slider, weather effects, reduced motion, location controls, active sessions, JSON export, account deletion. | Committed `99e7b27` |
| SEC-01 | Security Hardening & Isolation | Verified (Core) | `crates/server/src/security.rs` | Argon2id, HttpOnly cookies, CSRF origin check, rate limiting, security headers, `user_id` scoping on all queries. | `6/6` server tests + live Neon cross-user isolation test |
| PERF-01 | WASM Bundle & Static Assets | Verified (Release) | `profile.wasm-release` | Release WASM `1.52 MB` (`opt-level = 'z'`, LTO, `panic = "abort"`), 40x smaller than `61.7 MB` debug WASM. | Verified `cargo leptos build --release` |
| QA-01 | Tests | Superseded | [Testing guide](TESTING.md) | See current workflow | See CI |
| QA-02 | Live Browser E2E Screenshot Matrix | Blocked (Local) | Chrome remote debugging | Needs Chrome started with remote debugging enabled for automated multi-phase/viewport screenshots. | Documented blocker |
| OPS-01 | Docker & Production Hosting | Blocked (External) | Docker CLI, hosting approval, least-privilege DB role rotation | `Dockerfile`, CI workflow, `docs/sql/least_privilege_role.sql` prepared. Do not deploy without user approval. | Documented blocker |

## Repository Documentation Suite
- [PRODUCT_REQUIREMENTS.md](PRODUCT_REQUIREMENTS.md) — Vision, free-service ethos, and benchmarking takeaways.
- [ARCHITECTURE.md](ARCHITECTURE.md) — Crate boundaries, data flow, and environment pipeline.
- [DATABASE_SCHEMA.md](DATABASE_SCHEMA.md) — Non-destructive migrations and security invariants.
- [SECURITY.md](SECURITY.md) — Auth, session, CSRF, privacy, and open security actions.
- [TESTING.md](TESTING.md) — Verification commands, test coverage, and local Windows notes.
- [DEPLOYMENT.md](DEPLOYMENT.md) — Local D: drive workflow, zero-cost services, and hosting readiness.

## Next Queued Enhancements
1. **Calendar:** Week/Agenda view toggle and recurring event support.
2. **Today:** Journal autosave with explicit save status badge (`Saved` / `Saving...` / `Unsaved`).
3. **Goals:** Inline milestone progress history and target-date picker on create form.
4. **Finances:** Category spending breakdown bars and transaction edit modal.
5. **Content Studio:** Calendar view toggle alongside Kanban board.
6. **Monthly Reset:** Carry-over unfinished priorities button into the next month.
