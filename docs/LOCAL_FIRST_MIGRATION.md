# YearCraft — Local-First Encrypted Architecture Migration Matrix

- **Branch:** `feat/local-first-vault` (isolated from `release/unified-rc` at `492a7014971379f005224816a2acb821d7ace6a4`; PR #2 and PR #3 remain untouched).
- **Target Architecture:** Cloud handles **authentication & static app delivery only**. All personal life records, preferences, companion assets, and Personal Intelligence state live **encrypted on the user's device** (AES-256-GCM with per-vault random 256-bit DEK wrapped by Argon2id passphrase + recovery key).
- **Mandatory Expenditure:** ₹0. Zero paid AI services. Zero mandatory cloud sync.

---

## Phase 2 — Cloud Auth-Only Boundary (Retained on Server)

| Table / Endpoint | Purpose | Migration Action |
| --- | --- | --- |
| `users` (`id`, `email`, `password_hash`, security fields) | Account identity & Argon2id login hash | **Retain** (strip personal profile/preference columns in Phase 2 migration) |
| `sessions` (SHA-256 token hash, expiry, revocation) | `HttpOnly; SameSite=Lax; Secure` sessions | **Retain** |
| `/api/auth/register`, `/login`, `/logout`, `/me`, `/sessions`, `/sessions/:id`, `/oauth/:provider` | Authentication, rate limiting, CSRF | **Retain** |
| `/healthz`, `/readyz`, `/api/health` | Operational health probes | **Retain** |
| `/manifest.webmanifest`, `/sw.js`, `/offline.html`, `/icons/*.png`, `/pkg/*` | Static PWA shell delivery | **Retain** (never cache private records) |
| `/api/environment/weather`, `/api/environment/geocode` | Optional stateless public weather proxy | **Retain** (rounded coords only, no user records stored) |

---

## Phases 3–5 — Personal Data & Intelligence Migration Matrix (Moving to Encrypted Local Vault)

| Module | Current API Routes | Current DB Tables (51 total across 39 migrations) | Target Encrypted Vault Collection | Status |
| --- | --- | --- | --- | --- |
| **Vault Core** | *(new)* | N/A | `crates/shared/src/vault.rs` (`AES-256-GCM` + `Argon2id` + AAD + wrapped DEK + backup envelope) | **Implemented (this increment)** |
| **Browser Storage Layer** | N/A | N/A | IndexedDB (`yearcraft-vault-v1`, per-`user_id` stores, atomic txn, quota & persistent storage API) | Planned (Phase 3b) |
| **Home & Dashboard** | `/api/dashboard`, `/api/search`, `/api/occasions` | Aggregated queries, `occasions` | Computed locally from decrypted vault collections | Planned (Phase 4) |
| **Today & Tasks** | `/api/tasks`, `/api/tasks/:id`, `/api/planning` | `tasks`, `task_templates`, `planning_prefs` | `tasks`, `task_templates`, `planning_prefs` | Planned (Phase 4) |
| **Calendar** | `/api/calendar/events`, `/export.ics`, `/import` | `calendar_events` | `calendar_events` | Planned (Phase 4) |
| **Goals & Projects** | `/api/goals`, `/:id/progress`, `/:id/milestones`, `/api/goal-links`, `/api/projects`, `/api/balance` | `goals`, `goal_milestones`, `goal_links`, `projects`, `balance_weeks` | `goals`, `goal_milestones`, `projects`, `balance_weeks` | Planned (Phase 4) |
| **Habits & Routines** | `/api/habits`, `/:id/routine`, `/:id/toggle` | `habits`, `habit_logs`, `habit_skips` | `habits`, `habit_logs` | Planned (Phase 4) |
| **Focus Studio** | `/api/focus-sessions`, `/:id` | `focus_sessions` | `focus_sessions` | Planned (Phase 4) |
| **Finances & Cash** | `/api/finances/*`, `/api/cash` | `transactions`, `savings_goals`, `cash_accounts`, `cash_rules`, `savings_entries`, `cash_debts`, `cash_movements`, `budgets` | `finances`, `cash_book` (exact `Decimal`) | Planned (Phase 4) |
| **Health & Wellness** | `/api/health-logs`, `/water`, `/mood`, `/workouts`, `/meals`, `/wellness/*` | `health_logs`, `daily_moods`, `workouts`, `meals`, `wellness_prefs`, `wellness_events` | `wellness` | Planned (Phase 4) |
| **Learning & Career** | `/api/study` | `learning_records`, `learning_steps`, `study_topics` | `learning` | Planned (Phase 4) |
| **Journal & Private Notes** | `/api/journal`, `/journal/history`, `/api/notes`, `/notes/:id/history` | `journal_entries`, `journal_history`, `private_notes`, `note_history` | `journal`, `private_notes` (replaces single-tab draft recovery) | Planned (Phase 4) |
| **Library, Content, Vision** | `/api/books`, `/api/content`, `/api/vision-board`, `/api/monthly-resets` | `books`, `content_items`, `vision_board`, `monthly_resets` | `library`, `content`, `vision_board`, `monthly_resets` | Planned (Phase 4) |
| **Settings & Environment** | `/api/preferences/*` | `user_preferences`, `user_environment_prefs`, `custom_targets` | `preferences` | Planned (Phase 4) |
| **Auto-Rig Companion** | Local `localStorage` | Browser-local only | `companion_assets` (encrypted IndexedDB blob store) | Planned (Phase 4) |
| **Personal Intelligence Engine** | `/api/intelligence/*`, `/api/day-plan`, server `insights::worker` | `intelligence_prefs`, `intelligence_jobs`, `insights`, `intelligence_history`, `intelligence_predictions`, `period_reviews`, `planning_notices`, `effort_predictions` | Pure-Rust WASM Web Worker engine + local checkpoints (`intelligence_*`) | Planned (Phase 5) |
| **Account Export / Delete** | `/api/account/export`, `DELETE /api/account` | All tables | Encrypted backup export/restore + verified PostgreSQL → vault importer + local wipe | Planned (Phase 7) |

---

## Cryptographic Design Decisions (`crates/shared/src/vault.rs`)

- **Zero custom crypto:** Reuses audited RustCrypto crates already locked in `Cargo.lock` (`aes-gcm 0.11.1`, `argon2 0.5`).
- **Key separation:** Random 256-bit Data Encryption Key (DEK) is completely independent of the user's login password.
- **Dual key wrapping:**
  - `wrapped_dek_passphrase` — DEK encrypted with Argon2id-derived KEK from user's vault passphrase + unique 16-byte salt.
  - `wrapped_dek_recovery` — DEK encrypted with Argon2id-derived KEK from high-entropy recovery key + unique 16-byte salt.
  - Resetting an account login password **never** destroys access to encrypted personal records.
- **Authenticated encryption with AAD:** Every record uses AES-256-GCM with a fresh 96-bit CSPRNG nonce and binds `vault_id | user_id | collection | record_id | schema_version` into AAD so ciphertexts cannot be swapped across accounts, collections, or schema versions.
- **Zero raw keys persisted:** Only wrapped DEKs, salts, KDF parameters, and ciphertext are stored. Unwrapped `VaultKey` is zeroized on `Drop`.
- **Safe migration policy:** Existing PostgreSQL records are **never** deleted automatically. Any future import verifies record counts, relationships, financial `Decimal` totals, and recovery-key unlock before offering optional source cleanup.
