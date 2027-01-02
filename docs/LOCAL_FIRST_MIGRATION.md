# YearCraft — Local-First Encrypted Architecture Migration Matrix

- **Branch:** `feat/local-first-vault` (isolated from `release/unified-rc` at `492a7014971379f005224816a2acb821d7ace6a4`; PR #2 and PR #3 remain untouched).
- **Target Architecture:** Cloud handles **authentication & static app delivery only**. All personal life records, preferences, companion assets, and Personal Intelligence state live **encrypted on the user's device** (AES-256-GCM with per-vault random 256-bit DEK wrapped by Argon2id passphrase + recovery key).
- **Mandatory Expenditure:** ₹0. Zero paid AI services. Zero mandatory cloud sync.

---

## Phase 2 — Cloud Auth-Only Boundary (Retained on Server)

| Table / Endpoint | Purpose | Migration Action |
| --- | --- | --- |
| `users` (`id`, `email`, `password_hash`, security fields) | Account identity & Argon2id login hash | Retain historical records. No destructive migration is authorized. |
| `sessions` (SHA-256 token hash, expiry, revocation) | `HttpOnly; SameSite=Lax; Secure` sessions | **Retain** |
| `/api/auth/register`, `/login`, `/logout`, `/me`, `/sessions`, `/sessions/:id`, `/oauth/:provider` | Authentication, rate limiting, CSRF | **Retain** |
| `/healthz`, `/readyz`, `/api/health` | Operational health probes | **Retain** |
| `/manifest.webmanifest`, `/sw.js`, `/offline.html`, `/icons/*.png`, `/pkg/*` | Static PWA shell delivery | **Retain** (never cache private records) |
| `/api/environment/weather`, `/api/environment/geocode` | Optional stateless public weather proxy | Blocked in auth-only mode |

---

## Local-first acceptance against release/unified-rc

[Production tracker](PRODUCTION_TRACKER.md) owns detailed results and remaining checks. Verified applies only to the named journey. Local repository routes dispatch inside WASM. Auth-only servers reject personal endpoints. An offline unlock authenticates the vault credential and cannot consult server revocation while disconnected.

| Workflow | Status | Evidence or boundary |
| --- | --- | --- |
| IndexedDB vault and auth-only shell | Verified | Account isolation, transaction abort, concurrent writes, locking, authenticated browser restart and offline unlock |
| Recovery | Partial | Windows Chrome rejected a future schema, aborted a replacement after two successful record writes and verified byte-identical ciphertext, header and revision. Recovery-key restore after storage loss, simulated quota failure, races, lock and Chrome restart passed. Schema v1 only. No cross-version conversion or exhaustive relationship coverage claimed. |
| Home, search and personal dates | Partial | Local aggregation and route coverage. Full linked workflows outstanding. |
| Recurring tasks, dependencies and bulk edits | Verified | Windows Chrome restored a 45-minute estimate and prerequisite, rejected the inverse dependency and checked rollback after unlock. Cancelled deletion, normalized tags across two tasks, refused a duplicate template, completed an unscheduled Inbox copy and generated the next weekly task from the original. Undo here means cancellation before deletion. |
| Finances | Partial | Chrome verified transfers, repayment, budgeting and two savings contributions, 0.01 reserve and over-target rejection, restored Wallet 16.05, net 133.33 and two pending forecasts. Leap-day CSV 100.01 and 12.34 survived duplicate preview and restore. Monthly subscription triggered cash pressure and review-date approval. Calendar export confirmed reminder creation and undo. Rust covered budget overrun and same-day expense ordering. Broader irregular-income scenarios remain open. |
| Calendar and ICS | Verified | Windows Chrome rejected a missing New York spring time, converted two weekly 09:00 sessions to 14:00 and 13:00 UTC, exported and reimported with zero duplicates, and restored both from backup. Rust imported the export into a fresh vault. Supported subset only, bounded daily/weekly expansion and floating local export. |
| Goals and projects | Partial | Offline linked course and project, next-step task and guarded undo verified. Rust removed a shared 45-minute task from both scenario totals without losing the remaining unknown estimate. Local and server forecasts share dependency ordering and capacity calculations. Multi-goal deadline comparisons still need browser coverage. |
| Workload scheduling | Partial | Offline Chrome completed a prerequisite, approved a 45-minute block, verified the calendar export and undid the booking. Rust rejected a newly occupied slot and counted retried approval once. Local hour ranking requires five approvals across three dates in 90 days. Longitudinal preference ranking and overnight transitions still need browser coverage. |
| Habits and Focus | Partial | Offline measured habits, skips and recovery of paused sessions verified. Hardware interruptions and historical routines remain open. |
| Health | Partial | Windows Chrome confirmed incomplete sleep edits do not overwrite saved sleep during hydration changes. Confirmed sleep deletion preserved water and meals after reload. Rust verified withdrawal and deletion remove sleep averages and feedback, preserving reflections. Other erase categories need separate browser coverage. |
| Learning and career | Partial | Offline Chrome verified enrollment, Again then Remembered (one and three days), one studied topic and one completed review, exam and interview reminders and preservation after interview task deletion. Wider application stage transitions remain open. |
| Journal and private notes | Partial | Offline entry, private search, goal link and revision recovery from encrypted backup verified. Physical device transfer outstanding. |
| Library, vision, year dots and reviews | Partial | Offline Chrome verified book progress, image, mood and monthly edits. Closed weekly, monthly, quarterly and annual flow matched independently summed entries. Annual reflection reopened. Rust verified period rollover, saved reflection recovery, consent, project totals and median logged effort error. Archive indexes up to 100 closed periods using dates only. Full export coverage remains open. |
| Preferences and web companion | Partial | Windows Chrome verified Fern and a 90-minute interval. In tests/local-cold.cjs an online PNG upload, Wave hello, Fast and 72% arm spread survived offline restart. Slow selected offline survived encrypted backup replacement alongside the image, action and joints. No yc_wellness_ localStorage keys appeared. Chrome selected Top swoop, dragged a new curve and verified both control points after restart and restore. Rust rejects malformed and out-of-bounds coordinates before rendering. Image formats beyond PNG still need browser coverage. |
| Desktop companion | Blocked | Tauri bundling explicitly disabled and checked in tests/vault.cjs. Separate legacy origin has no authorized encrypted bridge. Do not distribute the native binary or enter private data in it. |
| Intelligence | Partial | Rust in WASM, consent-gated feedback, encrypted monthly, savings and task effort forecasts. Scenario totals include all open work. Older undated contributions affect balances only. Offline Chrome verified confirmation and undo for tasks, milestones, overdue reminders, savings deadlines and weekly targets. Rust covers duplicate replay and stale undo. Full notifications and worker parity remain open. |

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
