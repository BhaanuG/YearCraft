# YearCraft — Deployment Guide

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
