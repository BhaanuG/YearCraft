# YearCraft — Development Progress

| Phase | Status | Notes |
| :--- | :--- | :--- |
| Phase 0 — Environment & GitHub Initialization | Completed | Git repo initialized, remote `origin` configured, `.gitignore`, `.env.example`, and initial docs created. |
| Phase 1 — Product Requirements & Architecture | Completed | Cargo workspace (`shared`, `db`, `web`, `server`) scaffolded and verified with `cargo check --workspace`. |
| Phase 2 — Premium UI/UX Design System | Completed | Fraunces/Manrope/Doto typography, glassmorphic cards, light/dark & 2-color gradient tokens, responsive 10-module shell. |
| Phase 3 — Onboarding & Authentication | Completed | Argon2id password hashing, SHA-256 hashed session tokens, HttpOnly/SameSite/Secure cookie auth, `/api/auth/*` endpoints, `AuthState` context, `AuthModal`, sidebar account chip, and active session revocation UI. |
| Phase 4 — Core Application Modules | Completed | All 10 interactive modules wired end-to-end to Neon PostgreSQL via `/api/*` with clean empty states, typed WASM API client (`crates/web/src/api.rs`), and full CRUD endpoints in `yearcraft-db` & `yearcraft-server`. |
| Phase 5 — Interactive Experiences & Gamification | Completed | SVG mountain-climbing progression, exact-Decimal savings jar, habit streak counters, 365-day Year in Dots grid. |
| Phase 6 — Database & Persistence | Verified | Normalized PostgreSQL migration (`20270101000001_initial_schema.sql`) applied and verified on live Neon PostgreSQL. |
| Phase 7 — Security Engineering | Verified | CSP, X-Frame-Options, nosniff, Referrer-Policy, Permissions-Policy, CSRF Origin verification, auth rate limiting, Argon2id, SHA-256 session hashes, least-privilege SQL role guide (`docs/sql/least_privilege_role.sql`), and live IDOR isolation verified across all modules. |
| Phase 8 — Testing & Quality Assurance | Verified (Automated Suite) | 15/15 tests passing (`yearcraft-shared`: 8, `yearcraft-server`: 6 incl. Axum HTTP CSP/CSRF/429 regression, live Neon `neon_persistence`: 1 covering all 20 tables, expired sessions, and IDOR). `wasm32-unknown-unknown --features hydrate` and strict `clippy -D warnings` clean. |
| Phase 9 — Performance Optimization | In Progress | Added release optimization profile (`opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`), `wasm-release` (`opt-level = 'z'`, `lto = true`, `panic = "abort"`), and `[[workspace.metadata.leptos]]` build config. |
| Phase 10 — Production Deployment | In Progress | Multi-stage `Dockerfile`, GitHub Actions CI (now incl. WASM hydrate check), and least-privilege DB role SQL ready. Local host lacks Docker CLI for local image build. Remaining user actions: apply `yearcraft_app` role, rotate `neondb_owner` password in Neon Console, and choose a container host (Fly.io/Railway/Render). |
