# YearCraft — Security & Privacy Policy

## Controls Implemented
- **Passwords:** Argon2id hashing (`argon2` crate) with per-password random salt.
- **Sessions:** Cryptographically random session tokens; only SHA-256 hashes are stored in `user_sessions`. Cookies use `HttpOnly; SameSite=Lax` (plus `Secure` in production).
- **Authorization:** Server-side `require_user()` + `user_id` scoping on every private endpoint and SQL query.
- **CSRF & Headers:** Origin validation middleware, CSP, `X-Frame-Options: DENY`, `X-Content-Type-Options: nosniff`, auth rate limiter.
- **Input & Export Safety:** Validation in `crates/shared/src/validation.rs`, URL scheme checks for Vision Board images, CSV formula-injection neutralization (`csv_escape`).
- **Location Privacy:** Browser geolocation is optional, one-shot (never `watchPosition`), rounded to `0.1°` (~11 km), and never written to logs or location history.
- **Account Lifecycle:** Full JSON data export (`GET /api/account/export`) and permanent cascaded account deletion (`DELETE /api/account`).
- **Secrets:** `.env`, PDFs, dumps, and binaries are excluded via `.gitignore`. Never commit secrets or mock OAuth logins.

## Open Security / Infra Actions
- Production least-privilege DB role (`docs/sql/least_privilege_role.sql`) and `neondb_owner` credential rotation before public launch.
- Optional TOTP MFA, transactional email verification, and password recovery once SMTP/Resend credentials are configured.

## Recommendation retention and permissions

Authorization applies to the recommendation version, its source and any
affected row. A stale, foreign or unsupported action returns a conflict without
revealing another account's data. Action snapshots and evidence belong to the
same category as the source recommendation. Category withdrawal deletes that
history. Account export includes the action history and period summaries.
Account deletion cascades through both. Previous versions are pruned after 90
days during successful processing. Hosting suspension delays that cleanup.
