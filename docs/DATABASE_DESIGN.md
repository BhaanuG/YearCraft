# YearCraft — Database Design

## 1. Core Principles
- **Normalized PostgreSQL Schema** with UUID primary keys (`gen_random_uuid()`).
- **Strict User Isolation:** Every user-owned table has `user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE`.
- **Financial Precision:** `NUMERIC(14, 2)` mapped to `rust_decimal::Decimal`.
- **Timestamps:** `TIMESTAMPTZ NOT NULL DEFAULT NOW()`.

## 2. Planned Entities
- `users`, `sessions`, `user_preferences`
- `tasks`, `habits`, `habit_logs`, `daily_moods`, `journal_entries`
- `calendar_events`
- `health_logs` (water, sleep, steps), `workouts`, `meals`
- `goals`, `goal_milestones`
- `financial_accounts`, `transactions`, `budgets`, `savings_goals`
- `content_items`
- `vision_board_items`
- `monthly_resets`
