# YearCraft — Database Schema Overview

Migrations live in `migrations/` and are strictly **non-destructive**.

| Migration | Purpose |
| :--- | :--- |
| `20270101000001_initial_schema.sql` | Core tables: `users`, `user_sessions`, `user_preferences`, `tasks`, `habits`, `habit_completions`, `daily_moods`, `journal_entries`, `calendar_events`, `health_logs`, `workouts`, `meals`, `goals`, `goal_milestones`, `financial_transactions`, `savings_goals`, `content_items`, `vision_board_items`, `monthly_resets`. |
| `20270101000002_user_currency_and_year.sql` | Adds `currency` (`TEXT`, default `'INR'`) and `planning_year` (`SMALLINT`, default `2027`) to `user_preferences`. |
| `20270101000003_environment_preferences.sql` | Adds `user_environment_prefs` (`user_id PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE`) for mode, fixed scene, location mode, city label, coarsened `approx_lat`/`approx_lon`, timezone, backdrop opacity, weather effects, and reduced motion. |

## Key Invariants
- Every private table includes `user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE`.
- Every repository query filters strictly by `user_id = $1`.
- Monetary columns use PostgreSQL `NUMERIC` mapped to `rust_decimal::Decimal`.
- Precise GPS coordinates and location history are intentionally never stored.
