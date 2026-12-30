# YearCraft — System Architecture

## Workspace Crates
- `crates/shared` (`yearcraft-shared`) — Pure Rust domain models, DTOs, exact `rust_decimal` finance calculations, input validation, CSV formula sanitization, circadian solar/weather interpolation (`environment.rs`), and deterministic natural-language date parsing (`nlp.rs`). Zero DOM/network dependencies; runs identically on SSR, WASM, and tests.
- `crates/db` (`yearcraft-db`) — SQLx PostgreSQL connection pooling, embedded SQL migrations (`migrations/`), and strictly `user_id`-scoped repositories.
- `crates/web` (`yearcraft-web`) — Leptos 0.7 SSR + WASM hydration frontend, separate public (`PublicHeader`) and private (`Sidebar`) shells, `AuthGate`, centralized `EnvironmentContext`, `AtmosphericBackdrop`, and modular page files under `crates/web/src/pages/`.
- `crates/server` (`yearcraft-server`) — Axum 0.7 + Tokio server, REST API (`api.rs`), Argon2id + HttpOnly session auth (`auth.rs`), security middleware (`security.rs`), cached Open-Meteo Forecast & Geocoding proxy (`weather.rs`), static asset handlers (`/pkg/yearcraft-web_bg.wasm`, `/assets/landscape-bg.webp`, `/favicon.svg`), and Leptos SSR rendering.

## Data Flow & Cross-Module Sync
- **Single source of truth:** Neon PostgreSQL stores canonical records. `GET /api/dashboard`, `Calendar`, `Monthly Reset`, and `Year in Dots` derive views directly from those records instead of duplicating data.
- **Environment flow:** Browser local time + optional one-shot Geolocation (`0.1°` coarsened) / Open-Meteo Geocoding → server 20-min TTL weather cache (`in_flight_lock` deduplication + 429 backoff) → `localStorage` cache → CSS custom properties on `<html>` across every page.
- **Exact money:** `rust_decimal::Decimal` end-to-end (Rust ↔ JSON strings ↔ Postgres `NUMERIC`). Never `f32`/`f64` for financial math.
