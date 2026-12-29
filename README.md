# YearCraft

**YearCraft** is an interactive personal life-planning and productivity platform built with a full-stack Rust architecture (**Leptos**, **WebAssembly**, **Axum**, **Tokio**, **SQLx**, and **PostgreSQL**).

It helps users organize their year, build daily habits, track goals, monitor health & finances, maintain journals, and visualize personal growth through meaningful interactive experiences.

## Core Modules

1. **Today** — Personalized daily workspace with tasks, habit checklist, 5-option mood tracker, journal, water glass tracker, and streak tracking.
2. **Calendar** — Monthly & annual planning with events, task deadlines, and mood/habit indicators.
3. **Health** — Daily wellness tracking (water intake, sleep, steps, workouts, meals) and personal trends.
4. **Goals** — Primary & additional goals, milestones, progress controls, and an interactive mountain-climbing progression scene.
5. **Finances** — Income, expenses, monthly budgets, categories, and an interactive savings jar using exact decimal arithmetic.
6. **Content** — Content ideas, drafts, publishing calendar, platforms, and status tracking.
7. **Vision Board** — Personalized visual boards with secure image uploads, notes, and goal associations.
8. **Year in Dots** — Interactive 365/366-day annual mood visualization with monthly summaries and legend.
9. **Monthly Reset** — Guided monthly reflection preserving historical achievements, challenges, lessons, and next-month priorities.
10. **Settings** — Profile, theme customization, planner preferences, data export, session management, and account deletion.

## Technology Stack

- **Frontend:** Rust, Leptos (SSR + Hydration), WebAssembly, Tailwind CSS / Custom CSS, SVG & Web Animations API
- **Backend:** Rust, Axum, Tokio, Serde, Tower / Tower-HTTP, Argon2id
- **Database:** PostgreSQL, SQLx (compile-time checked queries & migrations)

## Getting Started

1. Copy `.env.example` to `.env` and configure `DATABASE_URL` and `SESSION_SECRET`.
2. Run database migrations:
   ```powershell
   sqlx migrate run
   ```
3. Build and run with Cargo Leptos:
   ```powershell
   cargo leptos watch
   ```

## Documentation

- [Requirements](docs/REQUIREMENTS.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Database Design](docs/DATABASE_DESIGN.md)
- [Development Plan](docs/DEVELOPMENT_PLAN.md)
- [Progress](docs/PROGRESS.md)
- [Deployment](docs/DEPLOYMENT.md)
- [Security](SECURITY.md)
