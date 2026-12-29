# YearCraft — Deployment Guide

## 1. Hosting Evaluation
Because YearCraft runs a persistent **Axum + Leptos SSR** Rust binary with **PostgreSQL**, serverless-only platforms (like standard Vercel static/Node functions) are not suitable for the full backend without adaptation. Recommended targets:
- **Compute:** Fly.io, Railway, Render, or a container-based VPS (Docker).
- **Database:** Neon PostgreSQL (serverless Postgres with `DATABASE_URL` SSL).

## 2. Production Checklist
- [ ] Set `APP_ENV=production`, `COOKIE_SECURE=true`, and a 64-byte `SESSION_SECRET`.
- [ ] Run `sqlx migrate run` against production PostgreSQL.
- [ ] Build release binary and WASM bundle via `cargo leptos build --release`.
- [ ] Verify `/health` endpoint returns `200 OK`.
