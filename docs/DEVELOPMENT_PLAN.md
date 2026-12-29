# YearCraft — Development Plan

| Phase | Scope | Acceptance Criteria |
| :--- | :--- | :--- |
| **Phase 0** | Environment, Git, GitHub, Docs | Repo initialized on `main`, `.gitignore` excludes `.env` & `*.pdf`, docs committed & pushed. |
| **Phase 1** | Cargo Workspace & Architecture | `shared`, `db`, `server`, `web` crates compile cleanly; `cargo check --workspace` passes. |
| **Phase 2** | Design System & Theme | Design tokens, Fraunces/Manrope/Doto typography, glassmorphic cards, light/dark & 2-color gradient themes, responsive shell. |
| **Phase 3** | Auth & Onboarding | Argon2id registration/login, HttpOnly cookie sessions, onboarding flow (name, word, 3 goals, 4 habits, 2 colors). |
| **Phase 4** | Core Modules | All 10 modules (Today, Calendar, Health, Goals, Finances, Content, Vision Board, Year in Dots, Monthly Reset, Settings) functional with real DB persistence. |
| **Phase 5** | Interactive & Gamification | Mountain climber, savings jar, streaks, confetti, time-of-day scenes driven by real data. |
| **Phase 6** | Database & Offline Sync | Full PostgreSQL schema, migrations, IndexedDB offline cache & sync, mandatory persistence test passing. |
| **Phase 7** | Security Engineering | CSRF, CSP, rate limiting, IDOR/auth-bypass tests, secret scan clean. |
| **Phase 8** | Testing & QA | Unit, integration, API, DB, and E2E browser tests passing; `clippy` & `fmt` clean. |
| **Phase 9** | Performance Optimization | WASM size optimized, lazy loading, DB query tuning. |
| **Phase 10** | Production Deployment | Dockerfile, CI/CD GitHub Actions, health checks, verified live deployment. |
