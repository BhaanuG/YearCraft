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
