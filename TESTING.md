# YearCraft — Testing Strategy

## Verification Commands
```powershell
cargo fmt --all -- --check
cargo check -p yearcraft-web --target wasm32-unknown-unknown --features hydrate
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
git diff --check
```

## Current Automated Coverage
- **`yearcraft-shared`:**
  - Exact `Decimal` finance summary, savings fill clamping, currency formatting, CSV formula-injection neutralization.
  - Leap-year day counts (`365`/`366`), habit streak math.
  - Validation (email, password, hex color, month-year).
  - Living circadian environment (all 6 phases, midnight safety, seasonal solstice shifts, fixed overrides, RGB midpoint, WMO weather codes, `0.1°` coord rounding, weather atmosphere modulation).
  - Natural-language date parsing (`nlp.rs`).
- **`yearcraft-server`:**
  - Argon2id roundtrip & rejection, session token SHA-256 hashing, cookie flags, CSRF origin validation, rate limiter, security headers middleware.
- **`yearcraft-db`:**
  - Live Neon PostgreSQL schema, persistence, and cross-user isolation test (`neon_persistence.rs`).
- **External APIs:**
  - Live verification of `https://api.open-meteo.com/v1/forecast` and `https://geocoding-api.open-meteo.com/v1/search` without API keys.

## Known Local Limitation
- Linking the full `yearcraft-server` test binary on Windows occasionally hits `os error 1455` (paging file limit) when mmap-ing `libyearcraft_web.rlib`. Run `cargo test -p yearcraft-shared -p yearcraft-db` when constrained; full workspace tests run in GitHub Actions CI.

## Disposable database and browser checks

The default workspace command skips the destructive worker test. The existing
persistence test also returns early without DATABASE_URL. Use the YearCraft CI
workflow for full verification. It provisions PostgreSQL 16, applies migrations,
sets YEARCRAFT_DISPOSABLE_DB=1 for queue_recovery and runs the workspace tests.
Never set that flag against a shared, staging or production database. The rollback
test deliberately adds a temporary constraint that rejects task acceptance.

The final CI step builds the hydrated WASM application and starts Axum on
loopback. tests/insights.cjs uses an isolated Playwright installation and Chrome
on the runner. It registers an account, creates a dated goal in the UI, inspects
the explanation, edits and accepts a task, undoes it, refreshes, filters and
dismisses. The server and database are discarded after the job. The browser
test is separate from the Rust test count.
