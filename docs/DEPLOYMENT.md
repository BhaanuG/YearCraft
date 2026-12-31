# YearCraft — Deployment Guide

## P4 staging and rollback

Use render.staging.yaml only with an isolated staging project. Review the free plan and confirm the selected branch and exact commit before provisioning. Set APP_URL to the assigned HTTPS origin with no path or trailing slash. DATABASE_URL and DATABASE_URL_UNPOOLED must refer to the same isolated database, with separate runtime and migration roles. No real user data or production identity provider keys belong here. Keep automatic deploys off. Require access controls at the edge before external testers use this service. Validate the provider-assigned PORT, /readyz, JS and WASM responses and secure cookie flags. CI exercises staging mode on loopback and does not certify external TLS or provider configuration.

Use a separate PostgreSQL 16 database and secrets for each environment. Never point staging at production. Set APP_ENV=staging or production, APP_URL to the canonical HTTPS origin without a trailing slash, and omit CORS_ALLOWED_ORIGINS unless additional trusted HTTPS origins are required. Terminate TLS at the trusted proxy. Secure cookies are forced in these modes. Use host-managed database secrets and keep access logs free of query strings, tokens and personal records.

Before upgrading, take a custom-format pg_dump in an encrypted restricted environment. Restore with pg_restore --exit-on-error into a fresh isolated database. Compare migration versions, per-account row counts, ledger sums, ownership and representative relationships before accepting the backup. Never use --clean on a live database. CI exercises this pipeline on disposable fixtures only.

Build the pinned candidate and WASM together. Start one staging instance, check /healthz for process liveness and /readyz for database access (204 ready, 503 unavailable). Exercise sign-in, private reads, export and deletion with synthetic accounts. Test restarts and database interruptions before rollout. Monitor status counts, latency, connection saturation and oldest due job without identifying records. Roll back to the previous matched binary and assets only after testing schema compatibility. Otherwise stop writes, restore separately, reconcile subsequent writes and obtain approval before switching traffic.

## 1. Hosting Evaluation (Rust + Axum + Leptos SSR)

Because YearCraft runs a persistent **Axum + Leptos SSR** binary with **PostgreSQL**, serverless-only platforms (standard Vercel static/Node functions) cannot host the complete server without major architectural changes.

| Platform | Rust/Docker Support | Free / Low-Cost Tier Notes | Neon PostgreSQL | Cold Starts / Trade-offs |
| :--- | :--- | :--- | :--- | :--- |
| **Fly.io** | Native `Dockerfile` | Generous free-ish allowances vary by account; pay-as-you-go for always-on VMs (requires card for some regions). | Excellent (TLS via `DATABASE_URL`) | Fast boot; supports `auto_stop_machines` and multi-region. |
| **Render** | Native `Dockerfile` | Free Web Service tier exists; spins down after inactivity (~15 min). | Excellent (outbound TLS) | Free tier has cold-start delay on first request after idle. |
| **Railway** | Native `Dockerfile` | Trial credit / usage-based pricing (no permanent free tier). | Excellent | Smooth DX and easy env var management. |

> **Recommendation:** For zero-cost initial demo deployment, **Render (Free Web Service + Neon Free Tier)** is the simplest no-card-required option if cold starts are acceptable. For always-on low-latency production, **Fly.io** is well suited once approved.

## 2. Production Environment Variables

Never commit real secrets. Set these in your host's secret manager:

- `APP_ENV=production`
- `APP_URL=https://your-domain.example`
- `COOKIE_SECURE=true`
- `CORS_ALLOWED_ORIGINS=https://your-domain.example`
- `DATABASE_URL` — **Pooled** Neon connection using least-privilege role `yearcraft_app` (`docs/sql/least_privilege_role.sql`)
- `DATABASE_URL_UNPOOLED` — **Direct** Neon connection using migration owner role (migrations only)
- `SESSION_SECRET` — 64-byte cryptographically random hex secret
- `LEPTOS_SITE_ROOT=/app/site`
- `LEPTOS_SITE_ADDR=0.0.0.0:3000`

## 3. Production Checklist
- [ ] Rotate `neondb_owner` password if previously exposed.
- [ ] Apply `docs/sql/least_privilege_role.sql` via direct connection.
- [ ] Point `DATABASE_URL` to `yearcraft_app` (never `neondb_owner` at runtime).
- [ ] Build release binary and WASM bundle (`cargo leptos build --release` / `Dockerfile`).
- [ ] Verify `/healthz` (or `/api/health`) returns `200 OK` with `"database": "configured"`.
- [ ] Verify HTTPS, CSP, `X-Frame-Options: DENY`, `HttpOnly; Secure; SameSite=Lax` cookies.
