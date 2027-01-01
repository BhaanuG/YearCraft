# YearCraft — Production Implementation Tracker

Last updated: 2027-01-01

## Local-first branch · in progress

Recent outcomes now reads up to ten accepted or modified task actions from the last 90 days of encrypted feedback. Task creation is distinct from current completion and does not imply goal achievement. Missing or foreign task references show unavailable status. The shared ranking regression covers these cases, scheduling consent and reset. Milestone actions, notifications, broader prediction horizons and a full browser action lifecycle remain partial.

Local monthly forecast correction after `7e9373e`. Each newly issued forecast stores the three-month median even when last month is selected. Only paired observed outcomes count toward comparison. Older archives without the candidate remain readable and contribute to issued forecast scores only. Selection requires the six-month chronological replay to favor the median and, once three paired predictions mature, lower absolute error with no higher squared error. The UI reports last-month MAE on the same evaluated months. In the synthetic `median_can_recover_after_three_baseline_selections` fixture the four issued errors are −10, 0, 10, 0. MAE 5, RMSE 7.07, bias 0 versus baseline MAE 7.50. This is regression evidence only.

PR #4 privacy regression on Windows Chrome. Local Vision Board cards now use device images decoded and re-encoded before encryption. Existing external links remain stored but hidden. Auth-only CSP excludes external images. The authenticated route test checks that policy, pins and decodes an image and checks network requests. With the server stopped, the cold profile test reopened a pinned image, recorded mood and an intentional habit skip, saved a journal entry and searched a goal-linked note. It rejected a changed ciphertext byte before restoring the intact multi-collection archive and verifying 48 pages read. Recovery of every individual field and schema upgrade remains unverified.

Native desktop remains excluded from local-first acceptance. Its separate origin and legacy localStorage queue have no encrypted browser vault bridge. Auth-only rejects legacy personal endpoints. Do not enter private data in that client.

### PR #4 Advanced Security review

The security test and initial disposition are recorded in `90c73ed`. In a subsequent Windows Chrome run with disposable PostgreSQL, local account export downloaded encrypted JSON byte-for-byte equal to the recovery archive. The cloud export link was absent. The Monthly Reset page loaded the summary, created a reflection, edited it and read the edited text back after reload and unlock. Rust covered exact month totals including leap day, stale edits and retention of existing reflection fields. These are user-requested summaries of records, separate from automated inference.

The [bot review](https://github.com/BhaanuG/YearCraft/pull/4#pullrequestreview-6582614426) summarizes checks rather than creating separate threads. GitHub check 164522389682 at `dc51c2b` has 23 annotations, all “Hard-coded cryptographic value”. Source dispositions below use that revision’s line numbers.

| Source | Disposition | Evidence |
| --- | --- | --- |
| shared/src/vault.rs 492–496, 510, 544, 567, 593–594, 607, 628–631, 654 | False positives for production (16) | Deterministic fixtures inside the test-only module. These values never enter a production vault. |
| shared/src/vault.rs 243 | False positive (1) | After successful authenticated unwrap and a DEK length check, copy_from_slice overwrites the entire destination before construction. |
| web/src/vault_store.rs 151, 290–293, 342 | False positives (6) | The initial buffers are filled via Web Crypto getRandomValues. Failure returns before wrapping, encryption or storage. The call sites cover individual records, both wrap salts and IVs, and archives. |
| Earlier check on 452eebc, shared/src/vault.rs 176 | False positive | Argon2id fills the output buffer before return. The other 23 earlier annotations correspond to the same sites above. Key derivation and unwrap temporaries now use Zeroizing. |

These dispositions concern fixed values only. A random 96-bit nonce has a nonzero collision probability. The authenticated browser regression rejects failure of the first 12-byte random request and checks both stores remain empty. It compares a sample of wrap and repeated backup IVs without recording credentials. This does not prove universal uniqueness.

No alert has been dismissed. Independent human acceptance still requires reviewing both wrapping paths, per-key nonce limits, restore ownership and archive parsing, session revocation versus offline access, and the separate open PR #2 draft.rs thread. Do not treat workflow success as sign-off.

Acceptance comparison against `release/unified-rc` at `492a701` for [draft PR #4](https://github.com/BhaanuG/YearCraft/pull/4). Verified applies to the named journey only. Implemented means a local handler exists. Partial means at least one original behavior or its test remains open.

| Workflow | Status | Evidence and open checks |
| --- | --- | --- |
| Registration, auth-only mode and task persistence | Verified | Real server HTML and cookie session, encrypted task, reload, integrity failure. Direct personal API probes blocked. SQL checks fixture ownership across public user_id tables except sessions. |
| Recurring tasks, dependencies and bulk edits | Partial | Rust recurrence and rollback cases. Full editing and undo journeys outstanding. |
| Finances | Partial | Chrome offline 41.25 expense and restart. Rust transfer and CSV cases. UI reconciliation of every debt, budget and savings flow outstanding. |
| Calendar and ICS | Implemented | Shared parser and export. Need full imported recurrence and timezone round trips through UI. |
| Goals and projects | Partial | Local links and progress. Need full linked deletion, undo and forecast equivalence checks. |
| Habits and Focus | Partial | Quantity skip and paused effort tests. Need historical schedule and interrupted session UI coverage. |
| Health | Partial | Selective sleep erasure preserves hydration in Rust. Full consent and derived insight cleanup across all record types outstanding. |
| Learning and career | Implemented | Study, revision and application handlers. Need linked scheduling and reminder journeys. |
| Journal and notes | Partial | Stale journal edit and private search tests. Full revision history restoration and links outstanding. |
| Library, vision, year dots and reviews | Partial | Verified book progress across restart and monthly reflection save, edit and reload. Vision, mood and wider review parity still open. |
| Preferences and web companion | Partial | Encrypted profile and companion settings, stale write regression. Native companion bridge remains open. |
| Recovery | Partial | Browser restore after IndexedDB loss with account session and recovery key. Invalid credential rejected. Rust rejects wrong owner, changed ciphertext, malformed typed records and future schema. Not all collection relationships or upgrade paths tested. |
| Intelligence | Partial | Synthetic six-month history followed by three forecasts. Last-month errors −10, −10, −10 give MAE 10, RMSE 10 and bias −10 in currency units. Removing an expense suppresses metrics below three observations. Finance consent withdrawal removes predictions. No real-user accuracy claim. |
| Physical devices and external review | Blocked | No physical mobile devices or independent human sign-off in this run. Existing cryptographic alert remains open for authorized review. |

Windows Chrome cold-start evidence on the build from `4773df8` includes reading progress (12 → 48 pages), calendar deletion and replacement after restart, persisted goal progress, project creation, course enrollment, rejection of an undated interview, a dated internship step with reminder and a meal check-in. The latter workflows ran offline with the local server stopped. This is scoped journey coverage, not complete CRUD verification.

**Desktop exclusion.** The native Tauri app runs in a different storage origin. Its legacy `desktop/src/index.html` uses a loopback API and an unencrypted localStorage queue. Do not distribute it as a vault client. No keys or records are bridged to it. The authenticated HTTP regression verifies rejection of its health reads, target reads, wellness events, water and mood writes. That rejection cannot protect data entered into a legacy installed client. Use the browser companion in vault mode. Native pairing and physical mobile checks remain release gates.

Earlier integration evidence at `0af027e` includes [CI](https://github.com/BhaanuG/YearCraft/actions/runs/53125079049) and [CodeQL](https://github.com/BhaanuG/YearCraft/actions/runs/53125079044). The history exception is scoped to the exact synthetic loopback credential fingerprint from the base commit. Current CI generates a fresh gate token. No production credentials are used.

Windows headless Chrome with local PostgreSQL 17 passed the authenticated route sweep in `tests/local-workspace.cjs`. Home, Today, Focus, Insights, Calendar, Health, Goals, Finances, Library, Content, Vision Board, Year in Dots, Monthly Reset and Settings opened without observed third-party or non-auth API requests. The test disables service workers to check unmodified server responses. This does not verify every action, native client or background transport.

The separate `local-cold.cjs` test passed locally across two persistent Chrome launches. After creating an encrypted task online, the test revoked the server session and verified a 401. With the app and database stopped, the cached service worker shell supported local unlock, task creation, reload and readback. No API response was present in Cache Storage. Session expiry does not wipe a local vault. A user with its independent credential retains offline access.

Local ranking now applies the shared bounded preference weighting within each urgency tier. It uses the last decision per recommendation key, excludes future decisions and those at least 90 days old, and counts completed linked tasks separately. The regression covers sparse feedback, recent and old decisions, completion, unrelated consent edits and reset. Daily checkpoint reads skip same-day monthly reevaluation until relevant financial changes. This does not implement a general incremental worker.

With `AUTH_ONLY_MODE=true`, personal requests run through the browser vault. Unsupported requests fail locally. Existing PostgreSQL records are untouched. Keep this mode isolated from production until migration and parity checks pass.

- `890036d` and `39f3611` introduced guarded vault transactions and local task and money operations. The repository reads an account snapshot and commits changed ciphertext with a revision check. Large vault reads still need performance testing.
- Local handlers now cover calendar and ICS, projects and goals, routines, focus, health, learning and career, journals and notes, books, mood, vision, reminders, preferences, companion settings and reviews. Handler coverage does not establish full UI parity or native companion support.
- Local analysis includes planning, recommendations and monthly financial forecast checkpoints. Forecasts require opening on day one before current-month entries. Missed forecasts are not backfilled. Full outcome tracking across categories, recommendation lifecycle parity, incremental worker execution and long-running catch-up remain open.
- Rust regressions in `local_life.rs` passed for private journal search and stale edits, companion write conflicts, account-checked selective sleep removal and quantity targets on skips. Chrome `tests/vault.cjs` passed restart, isolation, failed replacement, conflicting writes, locking and offline vault selection with a stopped fixture server. Private API responses were unavailable offline.
- With `YC_VAULT_PKG=target/site/pkg` and a local Leptos build, Chrome used the real WASM app with a synthetic account identifier. It created an encrypted vault, unlocked offline, added a task and a 41.25 expense, restarted with the same profile offline, unlocked again and verified the task checkbox, category and expense total. This runs in browser CI. Registration and authentication are separate from this fixture.
- Release gates include authenticated browser journeys, offline editing across the remaining modules, backup recovery with realistic relationships, and verification of network isolation across every personal workflow. Keep independent encrypted backups. Browser storage eviction can remove the only local copy.

## Status Legend
- `Verified` — Implemented, persisted in Neon PostgreSQL, authorized server-side, tested, and verified.
- `In Progress` — Partially implemented or actively being upgraded.
- `Blocked (External)` — Requires external credentials/services/approval (not mocked).

## Phase Tracker

| Phase | Area | Status | Notes / Remaining Work |
| :--- | :--- | :--- | :--- |
| 1 | Codebase & Feature Audit | Verified | Identified water-update data overwrite bug, relabel-only currency UX, missing milestone CRUD, static guest Home vs live signed-in Dashboard, missing CSV/account export & deletion. |
| 2 | Architecture & Non-Destructive Migrations | Verified | Added `20270101000002_user_currency_and_year.sql` (`currency`, `planning_year` with safe defaults). |
| 3 | Design System & Public/Private Shell | Verified | Warm Paper & Botanical Ink identity preserved; public shell separated from private workspace; peaceful 3D CSS ambient backdrop on public Home. |
| 4.1 | Home Dashboard (Signed-In) | Verified (Core) | Authenticated `/Home` powered by `GET /api/dashboard` (tasks, habits, exact balance, goal ascent, upcoming events, wellness, journal excerpt); public `/Home` stays calm consumer landing page (no infra jargon). |
| 4.2 | Today Workspace | Verified (Core) | Fixed hydration overwrite bug via `PUT /api/health-logs/water` (`upsert_water_only`); Enter-key forms, task completion, habit streaks, mood, water, and journal persist in Neon. |
| 4.3 | Calendar | In Progress | Month grid and agenda with event, task and goal dates. See P3 checklist for remaining interactions. |
| 4.4 | Health & Wellness | Verified (Core) | Activity rings, hydration, sleep (Enter submits), steps, workouts, meals/groceries persisted in Neon. |
| 4.5 | Goals & Milestones | Verified (Core) | Full `goal_milestones` CRUD (`POST/PATCH/DELETE`) wired on `/Goals/:id` alongside mountain ascent progression. |
| 4.6 | Year in Dots | Verified (Core) | 1–31 aligned header, leap-year support, interactive click-to-edit mood per day persisted via `PUT /api/mood`. |
| 4.7 | Monthly Reset | Verified (Core) | Live monthly activity summary (`GET /api/monthly-resets/summary`) displaying real tasks completed, habit check-ins, and moods logged. |
| 4.8 | Finances | Verified (Core) | Exact `Decimal` arithmetic, persisted currency preference (`GET/PUT /api/preferences/locale`), formula-safe CSV export (`/api/finances/export.csv`), illustrated Mason savings jar. |
| 4.9 | Content Studio | Verified (Core) | 4-column Kanban (`idea`/`draft`/`scheduled`/`published`), platform tags, create/advance/delete persisted in Neon. |
| 4.10 | Vision Board | Verified (Core) | Masonry canvas, validated `https://` image URLs, affirmations, create/delete persisted in Neon. |
| 4.11 | Settings & Account | Verified (Core) | Profile (Enter submits), appearance swatches, active sessions + revoke, JSON data export (`/api/account/export`), permanent account deletion (`/api/account`). |
| 5 | External OAuth & Media Uploads | Blocked (External) | Google/GitHub/Apple OAuth buttons honestly report missing `.env` credentials; Cloudinary/object storage credentials not configured. Never mocked. |
| 6 | Security Hardening | Verified (Core) | Argon2id password hashing, SHA-256 session token hashes, `HttpOnly; SameSite=Lax` cookies, CSRF Origin check, auth rate limit, CSP, `X-Frame-Options: DENY`, CSV formula-injection neutralization, strict `user_id` isolation & IDOR tests. |
| 7 | Automated Tests | See the current milestone | [Testing guide](../TESTING.md) and GitHub Actions provide per-revision results. |
| 8 | Performance & Release Build | Verified (Dev/WASM) | Historical builds predate P3. Measure optimized asset sizes again before release. |
| 9 | Production Deployment | Blocked (External) | `Dockerfile`, CI workflow (incl. WASM + CodeQL), and `docs/sql/least_privilege_role.sql` ready. Local host lacks Docker CLI; production host selection, `yearcraft_app` role creation & `neondb_owner` rotation require user approval. |

## Current intelligence milestone

This file is the authoritative tracker. Earlier phase labels describe historical
reports and have not been independently reverified for this milestone.

| Area | Status and dependencies | Acceptance evidence or remaining check |
| --- | --- | --- |
| P0 automatic processing | Verified in CI, requires migrations 006–009 and a running server | [Worker and database tests](https://github.com/BhaanuG/YearCraft/actions/runs/52676899774) cover concurrent claims, renewal, timeout, retry delays, stale publication, category invalidation and account deletion. Local midnight triggers review rollover. Host suspension delays work. |
| P0 analytical correctness | Verified for the current rules | Exact Decimal requirements across competing goals, cent rounding, sleep opt-in and sample minimum, deadline persistence, focused minutes excluding breaks and daylight-saving boundary checks. The overdue rule only reads incomplete past-due tasks. |
| P0 consent and feedback | Verified in CI | [Goal journey](https://github.com/BhaanuG/YearCraft/actions/runs/52676899774) covers the dated goal form, editable task, history, undo, dismissal and withdrawal. PostgreSQL tests exercise viewing, snooze, expiry of snooze, stale decisions, cross-account isolation and cleanup. |
| P0 action execution | Verified in disposable PostgreSQL | Task, milestone, calendar reminder, reduced habit target and later savings deadline use one transaction per version. Tests cover retries, concurrent acceptance, forced failure, rollback, undo of unchanged records and rejection after edits. The undo window is seven days. No automatic plan changes. |
| P1 finance | Migration 011 adds a 30-day Decimal preview and P0 reminders for recorded budgets, bills and competing month-end targets. Account snapshots exclude savings. Contributions debit recorded balances atomically with a request ID. | Leap-day ordering unit test and CI concurrent retry journey. Historical net flow and expected payments are independent. Manual reconciliation, one currency and monthly or single occurrences only. Unrecorded costs limit capacity estimates. |
| P1 scheduling and P2 focus | Scheduling CI passed at d815d8c. See P1.1 below. | Migration 017 adds recorded pauses, account checks, retry IDs and local start dates. [CI at aa6869b](https://github.com/BhaanuG/YearCraft/actions/runs/52724068901) covers recovery during pause, resume and replay. The timer stores no notes in browser recovery. |
| P3 and P4 | In progress | Browser journeys, accessibility, offline recovery and load testing required before release. |
| Insights workspace | Core verified in Chrome | /Insights shows filters, active suggestions and up to 100 history entries. Home shows three. CI exercises a 390px and 1280px viewport. Broader device and accessibility testing belongs to P4. |
| Period reviews | Migrations 008, 015 and 018. Requires scheduling consent. | Four closed periods, archive, reflections and text export. New snapshots include consented domain totals and planning accuracy where there are three comparable completions. Historical snapshots are preserved without invented backfill. |

## P1 planning milestones

P1.2 passed CI at fece506 including simultaneous contribution retries. P1.3 uses migration 015 and the existing Insights worker. Goals can group tasks by project name and link one habit and one savings goal. The calendar and productive focus share the task ID. Goal capacity uses up to 365 days of shifts and calendar events. It counts competing dated tasks first, clips overlapping bookings for each task and withholds dates if estimates are missing. The unit test covers leap day, overnight cutoffs and insufficient capacity. Milestone counts supplement manual progress and newly closed reviews. Migration 016 promotes project names to owner-scoped records. Goals → Projects supports standalone creation, direct task assignment, renaming across linked goals, archiving and restoring. Archive preserves obligations. Revision checks reject stale writes. Counts include each direct or inherited task once. Browser coverage includes linking, invalid duplicate IDs and consent withdrawal. [CI run 52714190576](https://github.com/BhaanuG/YearCraft/actions/runs/52714190576) passed on 83e9864 including WASM, disposable PostgreSQL, browser connections at 390px and cross-account write rejection. The journey also uses 1280px for Insights and Finances. The goal forecast orders competing deadlines and their prerequisite chains before dependent work. Completed prerequisites stop traversal. Shared prerequisites count once, and reservations before a predecessor finishes receive no credit. It models one feasible order when possible, without moving commitments. The estimate is conditional on recorded work and availability. Tests cover chains, cycles, missing estimates, stale revisions, archive and restore, and account isolation.

| Milestone | Implemented | Verification and limits |
| --- | --- | --- |
| P1.1 Scheduling | Migration 010. Today saves one recurring weekly availability window, break length, priority, deadline, an effort estimate and one prerequisite per task. Calendar adds timed and overnight events and up to 52 weekly occurrences. Insights offers editable choices for the next focus block through P0. | The Rust test checks overlapping commitments, overnight slots and breaks. The CI journey checks cycles, approval and Calendar persistence. Shifts crossing offset changes are excluded. Recorded focus counts toward the estimate and at least three completed same-title tasks within 180 days supply a median when the estimate is blank. Tasks awaiting prerequisites remain blocked. Suggestions reserve no time before confirmation. |

## P2 personal planning

[YearCraft CI on c72e732](https://github.com/BhaanuG/YearCraft/actions/runs/52733644309) passed the Rust, disposable PostgreSQL, WASM and Chrome checks. [CodeQL](https://github.com/BhaanuG/YearCraft/actions/runs/52733644198) completed both Rust and Actions analysis. Migration 019 removes title-bearing deadline notices on task deletion and undo. The browser journey covers 390px and 1280px viewports. These checks do not establish closed-browser push delivery.

| Capability | Implementation and acceptance | Evidence and limits |
| --- | --- | --- |
| Adaptive ordering | Within urgency, at least three decisions over 90 days contribute a weight from −5 to +5. Reset clears learned rankings, focus windows and comparable estimates without deleting actions. | Shared weight tests. Executed actions, completed work and reached goals are separate observations. No causal attribution. |
| Focus evidence | Most used four-hour window over six weeks, at least five sessions on three days. Productive minutes from at least three same-title completions supply an optional median. | Recovery and replay browser journey. Manual pauses are the only interruption signal. Sessions count on their local start day. |
| Briefing | Home and Insights load commitments, urgent work, available minutes and authorized domain reminders. Essentials limits the display to two lines and one suggestion. | Refresh on entry and feedback. Manual refresh covers external changes. No traffic to prevent hosting suspension. |
| Notifications | Persistent notices from recommendation and review publication. Read, snooze, local quiet time and optional generic push through configured subscriptions. | Disposable database checks quiet hours, snoozing, isolation and cleanup. Push requires VAPID, subscription and a running host. Closed-browser delivery is unverified. |
| Time previews | Compare recorded open effort with repeated seven-day availability, alternative study minutes, work time, deadlines, habit frequency and project effort. | Shared calculations and browser preview. A capacity comparison assumes repeated availability and cannot prove slot feasibility. No writes. |
| Review archive | Recent 100 snapshots, reflection and text export. Consent changes remove derived categories. Withdrawing scheduling consent removes entire reviews including reflections. | Database checks and mobile reflection workflow. Older records remain in account export. |

### Reading, balance and appearance
- Library stores title, author, total pages and current bookmark. Zero pages read means To read, the final page means Finished. Selecting a cover edits the same record.
- Goals includes a Monday-based weekly life balance wheel with eight self-ratings and an optional intention. Ratings start at a visible neutral draft of 5. The latest 53 check-ins are loaded. Earlier entries remain in account export.
- Insights → Review archive & reflections includes Monday–Sunday mood labels and logged day counts on saved weekly reviews when intelligence, scheduling and wellness analysis are enabled. Summaries are calculated on read without notes. Existing reflections remain editable and exportable.
- Settings → Environment pairs Mountain, Fern, Alpine and Terracotta with the existing light, dark and adaptive modes. Existing accounts default to Mountain.
- Migration 20270101000021 adds account-owned data with cascade deletion. Stale revisions return conflict. Acceptance coverage in tests/insights.cjs exercises progress, reload, account isolation, check-ins, wellness withdrawal and palette persistence against the disposable CI database. Browser evidence depends on that workflow passing.
## P3 workflow checklist
Use the exact PR head in [PR #2 checks](https://github.com/BhaanuG/YearCraft/pull/2/checks) for integration decisions. The historical runs below only cover their own revisions. The draft remains open.

| Workflow | Implemented and exercised | Open acceptance or scope limit |
|---|---|---|
| Tasks and Focus | Inbox, recurring successors, nesting, dependencies, templates, bulk organization, keyboard capture, live focus and timer recovery | Cancellation before deletion only. No post-delete restore. |
| Calendar and projects | Calendar agenda ranges, task and goal deadlines, ICS preview and round trip, boards, archived projects, milestones | Date moves affect one entry. Check for conflicts before confirming. No drag and drop, time editing or ongoing external calendar sync. |
| Search | Owner-filtered records, category filters, explicit journal lookup, private notes search, capture of tasks, reminders and expenses | No cross-module search of private notes. This is intentional. |
| Learning and administration | Applications, interviews, reminders, revision scheduling and cross-account denial | Course totals passed [the linked topic journey](https://github.com/BhaanuG/YearCraft/actions/runs/52888528934). [The Chrome run](https://github.com/BhaanuG/YearCraft/actions/runs/52890420271) reached restart testing after verifying leap-year reminders, calendar moves, and zero editor overflow at 390, 768, 1280 and 1440 px. [A subsequent run](https://github.com/BhaanuG/YearCraft/actions/runs/52891676687) verified encrypted recovery across a Chrome restart, logout cleanup and session rejection before the second registration reached the auth rate limit. The separate profile now starts in a fresh authentication window. No automatic reminders for existing unlinked records. |
| Habits and wellness | Ordered routines, rolling targets, amounts, skips, rest days, calendar gap prompts, account export | Health supports confirmed inclusive ranges for sleep alone, daily health, mood, meals, workouts and reminder events. Water, steps and health notes are grouped. Sleep erasure strips affected review averages and invalidates wellness insights and linked notices. Personal reflections are retained. An optional local time gates the daily briefing prompt on load. It does not trigger a background alarm. |
| Finance | Transfer and debt balances, CSV preview, reserve checks, one ledger currency and retry protection | Principal only. No automated interest or financial transfers outside the app. |
| Knowledge and journey | Journal revisions, linked notes, goal pins, actual milestones, leap-day edits | Journal drafts require an online save. Time capsules and user-curated timeline remain open. |
| Setup and offline | Optional Home setup and visibility, session-bound encrypted note queue, Focus timer | No offline cold start, global offline queue or cross-device offline merge. Account preferences filter matching navigation links. Today stays reachable for Tasks, Habits and Journal. Hiding links leaves authorization and analysis consent unchanged. |
| Release | Authentication, disposable PostgreSQL checks, browser automation and CodeQL | Inspect current run artifacts, manual screen reader behavior, contrast, touch and physical devices. No production deployment. |

Task series use the prior due date as the anchor. Completing a dated repeating task creates one next occurrence, preserving project, goal, priority and estimate. Overdue series advance one occurrence at a time. Reopening retains the successor. Existing free-text notes never activate a series. Today offers a cancellable pending delete before permanent confirmation. See migration 22 and tests/insights.cjs.
### P3 integration evidence

Release candidate baseline [5aa7841 CI](https://github.com/BhaanuG/YearCraft/actions/runs/52898079360) and [CodeQL](https://github.com/BhaanuG/YearCraft/actions/runs/52898079367) passed against main 453f7e9. Use the [PR head checks](https://github.com/BhaanuG/YearCraft/pull/2/checks) for the current revision. The release regression suite adds disposable SQL fixtures for insight, notice, report and snapshot invalidation, expired note sessions, keyboard date errors and reduced motion. CI applies migrations 22–36 on a fresh database. This does not establish upgrade performance on production volumes.

Manual release gates remain for screen-reader speech and reading order, physical touch devices, and the shared sign-in dialog’s initial focus, containment, Escape and focus restoration. Signed-out routes use the separate sign-in page through AuthGate. Automated fieldset audits do not certify the whole application. Archived exports and already delivered device notifications cannot be recalled. Never rely on a pending note surviving session expiry.

[Navigation and wellness CI](https://github.com/BhaanuG/YearCraft/actions/runs/52896449742) verified hidden and restored navigation, direct route access, account rejection, confirmation, date boundaries and repeat sleep erasure. [CodeQL](https://github.com/BhaanuG/YearCraft/actions/runs/52896449745) passed. The browser suite now also checks note editor focus, unreadable queue entries, storage failure and scoped axe WCAG A/AA checks on the editor and deletion fieldsets. These checks cannot establish assistive technology compatibility across the application.

At `8845118`, [workspace, PostgreSQL, WASM and browser checks](https://github.com/BhaanuG/YearCraft/actions/runs/52811925859) and [CodeQL](https://github.com/BhaanuG/YearCraft/actions/runs/52811925250) passed. The next browser run at `3e0cc15` timed out selecting a linked goal. The Vision Board and study selectors now have explicit accessible names. Check the latest PR run for coverage of those workflows.
- Branch p3/workflows, draft PR #2. Task work in cca4f25 passed local formatting, strict Clippy and workspace tests. Confirm browser and database results on the head of the PR before integration.
- Home expands account-scoped literal search across task text, projects, goals, calendar, active habits, finances and reading records. Journal text requires selecting Journal. Shows 50 matches, with module links, goal detail links and inline journal retrieval. Search uses a POST body. Home capture reuses the task parser, all-day reminder and Decimal expense endpoints.
- Calendar agenda groups scheduled entries and open deadlines for a selected day, ISO week, month, year or future range. Event-only ICS export uses floating times and UTF-8 line folding. Reminders do not block availability. Calendar import is documented below. Keyboard date changes compare the original date and owner and require confirmation. Other entries on the chosen day are counted, without implying an exact conflict analysis.
- Year in Dots opens the current browser year, supports 2000–2100 and preserves existing notes on mood-only edits. Browser coverage includes 29 February 2028. See tests/insights.cjs for mobile, tablet and desktop interaction checks. Viewport coverage alone does not verify visual quality.
### P3 task organization
- Migration 23 adds a parent link, category, tag list and user-owned template snapshots. Task selection replaces one field across up to 100 records per planning transaction. Parent links group tasks only. Scheduling still uses the independent prerequisite link. Deleting a parent keeps the children. Stopping repetition applies to open occurrences.
- Template copies omit dates, recurrence, nested links and completion. Only one template per title can be saved. Recorded task effort excludes breaks and invalid sessions. Regression cases cover circular parents, duplicate IDs, ownership, tag normalization and copying to Inbox in tests/insights.cjs.
- CI run 52774170293 passed the task inbox, repeat and pending-delete journey for cca4f25 on the PR. Verify later changes against their own workflow runs.
### P3 ledger safeguards
Search description and category, filter month and direction, and reconcile displayed totals and expense categories against filtered transactions. CSV input is pasted in the exported six-column order, up to 500 records and 256 KiB. Preview flags matching records by date, direction, amount, normalized category and exact description. Identical legitimate payments should be entered separately. The server checks the preview again under the owner's preference lock. Exported formula-safe apostrophes are preserved as literal text. No automatic conversion or bank connection is provided. Existing currency is locked for accounts with financial data, and changing a new account's currency preserves its planning year. Tests live in server ledger.rs and tests/insights.cjs. Transfers, debts and multi-currency migration remain outside this increment.

CI 52775831440 and CodeQL 52775831468 passed on 39e9d8e. These runs cover the search, capture, agenda, ICS export and multi-year reflection increment.
### P3 routines
Habit settings support named groups ordered by position, Monday–Sunday eligibility and rolling seven-day targets. Explicit skips are separate from incomplete logs. Home, Today, briefing and new habit recommendations use eligibility and completion status. The previous 28 days show completion and intentional skip counts. History is exported with the account. Quantity-based targets and reminders linked to calendar availability remain open. Migration 24 preserves existing schedules. Browser regression covers edits, authorization, invalid day selections and undoing a skip.
- PR CI 52778107452 and CodeQL 52778107508 passed for b96b3d9. PR CI 52778848090 and CodeQL 52778848075 passed for 7d56f78.
### P3 journal reliability
Daily Journal in Today supports date selection, title editing, autosave after a 1.2-second pause and explicit save. An update must include the previous server timestamp. Conflicting writes return 409. Up to ten previous versions are retained per entry for explicit recovery and included in account export and deletion. Journal text stays out of automatic analysis and default search. Do not leave before the Saved state. No offline draft persistence is implied. Browser checks exercise autosave, recovery, simultaneous writes and cross-account isolation.
### P3 projects
Migration 26 adds project descriptions and deadlines. A direct assignment can be marked as a milestone. Its completion comes from the task. Board groups show ready, waiting on a prerequisite and completed tasks. Timeline uses actual completion timestamps or upcoming deadlines and flags work due after project end. Focus minutes exclude breaks. Goal and direct task membership are counted once per project. This displays current records, not an immutable activity log. Browser coverage checks an independent milestone, deadline and timeline alongside the existing link and archive workflow.
### P3 vision and reflection
Vision Board reuses the existing goal_id relationship. Link edits compare the previous goal and check both records against the authenticated owner. The timeline uses recorded completion timestamps, leaving undated and reopened items out. Goal progress and milestone counts are distinct. Private journal text never appears here. PR CI 52808584698 and CodeQL 52808584586 passed on dec3a14 for journal history, recovery and concurrency.
### P3 study and revision
Migration 27 adds study state to the existing task record. Under Goals, create a topic with a subject, estimate, optional goal and final review day. Use Today for completion and Focus Studio for recorded task effort. Once completed, the user selects a recall rating and approves the date. The deterministic ladder is 1, 3, 7, 14, 30 and 60 days from the account-local review date. Remembered advances, Hard steps back, Again resets. The optional final date caps the next task. The transaction locks the source, checks completion and dates and creates at most one successor. No forecast of memory retention is made. See shared study tests and tests/insights.cjs. Course and career records are described below.

### P3 calendar import
Calendar previews local UTF-8 ICS files (up to 256 KiB and 200 VEVENTs). Confirming sends the file for the same server validation and one database transaction. Migration 28 deduplicates by account and source UID. Existing events are never overwritten. YearCraft exports use local record IDs, so reimporting your own live records skips them. A different source UID can represent the same commitment and deleting an event allows reimport.

Supported fields include UID, summary, description, category, floating local time ranges shorter than a day, start-only reminders and single-day dates. UTC and named IANA times convert once to the selected local clock. Daily and weekly RRULEs require COUNT, support INTERVAL and expand to at most 200 individual events with stable occurrence IDs. Repeated imports skip existing IDs. DST gaps, ambiguous zoned times, embedded VTIMEZONE, alarms, exceptions, unbounded repeats and unsupported properties reject the file. Export preserves the resulting local dates and times as individual events, without ongoing zone or recurrence rules. No calendar subscriptions or automatic updates. See calendar_import tests and the authenticated import, retry and round-trip checks in tests/insights.cjs.


### P3 cash movements and outstanding debt
Migration 29 stores principal snapshots and completed movements in the account currency. Recording transfers or principal repayments updates both balances in one transaction and preserves the source reserve. Retry IDs identify one movement per user. Neither movement is income or an expense. No bank connection, scheduled debit, amortization or interest calculation. Enter expected payments separately as bills. Tracked net uses one database snapshot of balances less debt plus account-funded savings capped per goal at current progress. Exclude transferred savings and outstanding debt from manually entered balances. Manual goal progress alone is not an additional asset. The cash plan shows 20 recent movements and the account export includes the full ledger.

Authenticated tests in tests/insights.cjs cover account isolation, rejected overpayments, retry races, exact balances, reload and conservation of tracked net balance.


### Learning and career records
Goals supports course, exam, certification, internship and job timelines. Migration 30 stores dated status entries with optional notes and owned goal and project links. A task date creates a linked responsibility, and a time adds a separate local calendar reminder. Focus totals come from completed non-break sessions. Status changes append history and never close earlier tasks or move reminders. Task and reminder dates remain independently editable in their source modules. Migration 35 connects new study topics to owned courses by ID. Topics inherit the project and default goal, and later reviews preserve those links. Course counts separate initial topics from reviews using the stored recall value. Only completed tasks count as studied, and valid focus logs contribute minutes independently. Removing a task also removes it from these totals. Earlier subjects remain independent until explicitly linked. No background delivery guarantee. Browser coverage exercises application, interview, task, reminder, stale write and foreign goal rejection.


### Measured routines
Migration 31 adds optional daily whole-number targets and units. Existing habits keep checkbox completion until configured. Today records the daily total by replacement. A partial total does not count as a completed day. Each measurement stores its original target and unit. Changes affect future entries, preserving past results. Existing weekly goals, weekday selection, ordered groups and skips still apply. The optional daily brief shows progress and the next same-day working-hours gap from the scheduling engine only when scheduling analysis is also enabled. A gap is not a reservation or a guarantee of fit. Per-habit timed alerts remain open.


### Private notes
Today opens notes on demand alongside the journal. Migration 32 scopes entries to their owner. Users can name collections, pin, favorite, archive, restore and search private text in memory. Notes are excluded from ordinary search and intelligence. Explicit save checks revisions and leaves conflicts in the editor. Account export includes notes and owner deletion cascades. Migration 34 retains the previous ten revisions, with a preview before loading into the editor. Saving checks the current revision and validates the chosen project and goal against their owner. The initial list and explicit private search use 25-row pages. Search text travels in an authenticated POST body. A concurrent edit can move a result ahead of the cursor, so restart search to refresh.

### Interrupted private note saves
Open notes while signed in and online. Each explicit save queues a separately encrypted AES-GCM mutation in local storage before sending. Leave queued allows other notes to be edited. Retry each pending item after reviewing its contents. A legacy single-tab draft is also recoverable. A failed request leaves the editor open. After reconnecting, retry there or reload Today and open notes in the same session. An identical retry acknowledges the original revision. A conflicting edit requires a separate copy or discarding the draft. Confirmation, discard and in-app logout clear the copy. The session-specific key stays out of browser storage. Other tabs cannot recover the draft with a different session. A tab or browser restart requires the same surviving session cookie and browser profile. Losing the session, clearing storage or blocking storage can lose unsynced edits. No plaintext or key is persisted. An expired session may leave unreadable ciphertext until in-app logout. This does not provide offline startup, background delivery or a general mutation queue.

[Learning](https://github.com/BhaanuG/YearCraft/actions/runs/52847567923), [quantities](https://github.com/BhaanuG/YearCraft/actions/runs/52848115791) and [notes](https://github.com/BhaanuG/YearCraft/actions/runs/52848788512) passed PR CI before recovery work. The current PR checks cover the integrated branch.


### Optional setup and Home visibility
Migration 33 stores hidden overview sections on the owner's preferences. The optional setup guide links existing goal, working-hours, currency, timezone and consent workflows. Saving choices completes setup without changing consent or adding records. Hiding Journal suppresses the dashboard excerpt. This is a display preference, not an authorization boundary. The approved link filter maps Health to Wellness and preserves shared Today, Home and Settings access. Companion interfaces are unchanged. Browser coverage checks keyboard selection, reload, invalid names and continued explicit private search.


### P3 integration checks
- [Encrypted recovery CI](https://github.com/BhaanuG/YearCraft/actions/runs/52856925421) and [CodeQL](https://github.com/BhaanuG/YearCraft/actions/runs/52856925438) passed. The browser test interrupts a response after commit, reloads the same tab, retries and rejects a stale edit.
- [Optional setup CI](https://github.com/BhaanuG/YearCraft/actions/runs/52858335206) and [CodeQL](https://github.com/BhaanuG/YearCraft/actions/runs/52858335202) passed. The browser uses keyboard input under reduced motion and verifies Home choices after reload.
- The account export now includes health and mood logs, target settings and wellness reminders, and fails on read errors instead of substituting empty lists. The export is not an atomic snapshot across concurrent changes. Browser regression checks cover exported notes, milestones in learning records, measured habits, movements and denial of access after deletion. The disposable database test uses equal record IDs across two accounts and checks note, learning record and step counts before and after deleting each test account. Manual assistive technology and device checks remain open.


### Personal dates and preparation
Home offers annual reminders for birthdays, anniversaries, expiries, warranties and renewals, plus shopping, travel and household checklists. Preview dates before committing. February 29 maps to February 28 in non-leap years. A lead time or checklist creates an ordinary dated preparation task with optional subtasks. One transaction creates the events and tasks. Existing import IDs prevent duplicate retries while reminders remain. Changes and deletion apply to individual records, with no ongoing series or bank connection. No contact database, document storage or background delivery is implied.


## P4 verification

- [Cash consistency](https://github.com/BhaanuG/YearCraft/actions/runs/52903360695) passed. Manual progress of 32,000 adds nothing to 500.01 held in an account. Two concurrent submissions for one 400.01 contribution retain 500.01 net. Adding 45.67 in a second account and 12.34 debt yields 533.34.
- [Upgrade rehearsal](https://github.com/BhaanuG/YearCraft/actions/runs/52903814559) verified synthetic identity, task, health and account values through migration 21 to 36 and a PostgreSQL 16 dump/restore. The later benchmark step failed on the WASM filename. See PR head checks for the corrected run. No production records or external targets.
- APP_ENV=production or staging requires HTTPS, secure cookies and database startup. Use /readyz for database checks. See DEPLOYMENT.md for restore and rollback.
- [Baseline run](https://github.com/BhaanuG/YearCraft/actions/runs/52904709352) passed migration, restoration and 1,980 reads. At 10/50/100/500 concurrent users p95 was 43/54/99/1158 ms with zero errors. Capacity CI uses three concurrent waves per tier, 20 tasks per synthetic account, against a loopback debug server. Timings include session validation and response parsing. Connections and RSS are end-of-tier samples. CPU time includes server background work. Do not extrapolate to sustained traffic.
- a4e4b49 checks leap-year month ends, ceiling rounding, feedback weights, negative inputs and scenario overflow. The browser suite now builds the WASM release profile. The disposable service alone is paused to exercise database failure and recovery.
- Remaining gates include broad analytical backtesting, advisory and history scans, independent security disposition, isolated hosted staging with interruption and rollback tests, physical devices and screen-reader review. No deployment authorization.


### Completion sprint evidence
- Run cargo test -p yearcraft-shared --test replay for chronological holdout scoring and independent reference cases. For 32,000 → 41,000 → 53,000 → 63,000 at a planned 10,000 per month, signed errors are +1,000, −2,000 and 0. MAE is 1,000 and bias is −333.33. The first point and stale July observation are excluded. These are synthetic values only. Other cases check financial pressure, schedule capacity, study intervals, habit skips, sleep thresholds and feedback weights against known answers.

- 8ce7088 adds migration 37 for successful publication timestamps and drains overdue work sequentially with 100 ms yields. Idle checks remain one minute apart. Tests cover concurrent claims, stale leases and recovery. Period catch-up summarizes the latest closed interval of each type.
- RustSec checks the workspace lock against the all-feature, all-target dependency graph. RUSTSEC-2026-0459 and RUSTSEC-2023-0071 occur only in optional SQLx lock entries. Recheck at every build. History scan exceptions cover two historical font lists identified by commit, rule, file and line. No broad path exclusions. AES-GCM evidence is attached to [the open human review](https://github.com/BhaanuG/YearCraft/pull/2#discussion_r5106093934).

- [Mixed run and restart recovery](https://github.com/BhaanuG/YearCraft/actions/runs/52911221652) passed 5,094 requests over 61.17 seconds with 12 sessions, 4 ms median and 23 ms p95. This is a debug server in CI. [Staging mode smoke](https://github.com/BhaanuG/YearCraft/actions/runs/52911699333) serves the packaged hydration files outside the source directory and checks secure cookie flags. Hosting remains configuration-only.
- Accessibility edits cover account labels, keyboard dialog containment and return, and offline meal state rollback. The standalone WASM fixture tests the shared dialog without shipping a test trigger. On Windows start Narrator with Ctrl+Windows+Enter, use Tab on Sign-In and confirm each field is announced. On Health use Space to toggle a grocery item offline, expect an announced failure and unchanged state, reconnect and retry. At 200% zoom confirm the date range error is announced and controls remain reachable. With VoiceOver or TalkBack repeat on a physical phone and confirm focus order and touch accuracy. Record browser, OS, screen reader and failures before release.


### Personal intelligence — cash flow
Six consecutive closed months with both income and spending support three rolling comparisons. Use the three-month median only for lower MAE and no higher RMSE than last month. Historical extremes are illustrative, never spendable balances or confidence bounds. Synthetic net series 100,100,100,150,100,100 gives median MAE 16.67 vs 33.33 and RMSE 28.87 vs 40.82 (shared replay tests). No population accuracy claim. Savings alternatives assume equal deposits.


### Recorded effort calibration
Successful publication stores up to 100 first estimates for unstarted tasks without manual estimates. Same-title median uses at least three completed tasks in 180 days. With three prospective outcomes the latest completion wins if median MAE fails to improve or squared error increases. Outcomes are recorded focus only, joined at read time. Day outcomes report MAE, RMSE and bias. Export includes forecasts. Reset, disabling adaptation or scheduling, renaming, reopening and manual estimates clear affected predictions. Expired rows age out at successful publication. Disposable queue regression covers owner separation, three 35-minute predictions against 40 logged minutes and reset. No real-world accuracy estimate yet.
Feedback blends bounded 90-day and 30-day scores equally only after three recent decisions. Completion is a signal of follow-through, not proof of impact.


### Context for habits, study and wellness
Partial habits use the saved daily target. The 28-day counts do not infer misses. Same-date study reviews prioritize earlier study cutoffs then weaker ratings. Consecutive Hard ratings shorten a proposed interval to one day within the cutoff, subject to approval. No retention probability is inferred. Existing consented sleep advice can compare medians for sleep, water and steps over 5–7 matched weekdays. Default zeros excluded. These are descriptive comparisons only. No new mood, energy or causal model. Synthetic unit coverage includes a missing day, zero, outlier, partial targets and consecutive ratings. Savings browser regression passed CI run 52919709529.

### Analytical corrections (fold alignment, direction, intervals & multi-factor evidence)
- `Score` now records exact `fold_dates: Vec<NaiveDate>`. `adaptive_beats_baseline` verifies identical chronological evaluation dates (not just sample counts), `scored >= 3`, strictly lower MAE, and non-increasing RMSE.
- `EvidenceQuality::from_samples` never promotes 6+ observations to `EstablishedPattern` on count alone. `assess_evidence` additionally checks completeness (`>= 80%`), recency (`days_since_last <= max_age_days`), relative error (`mae / scale <= 35%`), and baseline parity.
- `scenario_band` accepts `OutcomeDirection` (`HigherIsBetter` vs `LowerIsBetter`) and clamps residual signs so `expected` always lies between `conservative` and `optimistic`.
- `interval_coverage` returns `IntervalStats` separating malformed intervals (`lower > upper`) from legitimate forecast misses; `coverage_pct` excludes invalid bounds and returns `None` when no valid intervals exist.
- All arithmetic in `accuracy.rs` uses checked `Decimal` operations (`checked_add`, `checked_sub`, `checked_mul`, `checked_div`).
- Synthetic replay reference checks passed (`crates/shared/tests/replay.rs`): 6/6 green. These are synthetic checks, not real-world user accuracy percentages.

### Persistent prediction tracking and automatic maturation evaluation (migration 039)
- Added `migrations/20270101000039_prediction_outcomes.sql` creating `intelligence_predictions` (owner-scoped with `ON DELETE CASCADE`, `category`, `subject_key`, `model_version`, `issued_at`, `horizon_date`, `predicted_value`, ordered `lower_bound <= upper_bound`, `evidence_quality`, `assumptions`, `actual_value`, `signed_error`, `evaluated_at`, `status`).
- Unique index `(user_id, category, subject_key, horizon_date)` prevents duplicate predictions and duplicate evaluations.
- Triggers `trg_forget_disabled_predictions` and `trg_forget_reset_predictions` automatically purge affected prediction rows when global or category consent is withdrawn or when personalization is reset.
- Wired `crates/server/src/cash.rs::history_context` to persist monthly net cash-flow forecasts (`cash-median3-v1` vs `cash-last-baseline-v1`), compute residual-ordered `conservative / expected / optimistic` `Decimal` scenarios (`HigherIsBetter`), evaluate matured prior closed months with zero future leakage, and surface MAE, RMSE, bias, and `EvidenceQuality` labels directly in recommendation supporting data.
- Added `maintain_predictions` inside `crates/server/src/insights.rs::process` for bounded 180-day retention, source-goal deletion cleanup, strict horizon-window evaluation (`horizon_date..=horizon_date + 3 days`; later missed horizons marked `expired` instead of fabricating outcomes), lease + consent write guards preventing concurrent worker recreation of revoked predictions, and real pace-based savings forecasts (`savings-pace-v1`: `current_amount + observed_monthly_pace * remaining_months` from recorded `savings_entries` contributions — target kept strictly separate in `assumptions`).
- Fixed the SQL bind parameter bug in `maintain_predictions` (`j.lease = $3::uuid` instead of `$2::uuid`), extended source-goal deletion cleanup to cover all derived `savings` predictions (not only `pending`), and added ignored disposable-PostgreSQL regression test `savings_prediction_lease_consent_and_deletion`.
- Standardized signed forecast error convention across all tracked categories: **`signed_error = predicted_value - actual_value`** (positive = over-predicted, negative = under-predicted).
- Added authenticated **`GET /api/intelligence/predictions`** (`crates/server/src/api.rs`, `main.rs`) returning owner-scoped per-category & per-model `unit` (`currency` vs `minutes`), `MAE`, `RMSE`, `bias`, `evaluated / pending / expired` counts, `evidence_quality`, and latest 50 predictions — including live `effort_results` for `task_effort`.
- Surfaced **`Prediction accuracy & evidence`** inside **Insights & next steps** (`crates/web/src/pages/home.rs`) with lazy loading, explicit units, model separation, plain-English error convention, and honest insufficient-data messaging.

### Final release acceptance baseline (2027-01-01)
- **Verified code baseline:** `522e8b8536e9559ca494ff0b11a66c6920e7451b` on `p3/workflows` (PR #2).
- **Automated CI:** [YearCraft CI 53025429163](https://github.com/BhaanuG/YearCraft/actions/runs/53025429163) (**success**) and [CodeQL Advanced 53025429150](https://github.com/BhaanuG/YearCraft/actions/runs/53025429150) (**success**).
- **Key fixes verified in this baseline:**
  - `c0ce314`: Fixed `j.lease = $2::uuid` → `$3::uuid` in `maintain_predictions`, extended goal-deletion cleanup to all `savings` predictions, and added disposable PostgreSQL test `savings_prediction_lease_consent_and_deletion`.
  - `9dfe704`: Switched savings pace contribution queries from nonexistent `cash_movements` columns to the real `savings_entries` table (and `cash_accounts` setup in test).
  - `59d8361`: Resolved Clippy `sort_by_key` lint in `crates/web/src/pages/finances.rs`.
  - `637bfd9` / `65d718e` / `522e8b8`: Fixed card `<legend>` WCAG contrast (`var(--yc-ink-muted)` → `var(--yc-ink)`, 10.98:1–13.51:1 in Fern dark and 11.78:1–13.51:1 in Fern light) and settled CSS transitions/inline env vars in the `Organize tasks` light-theme axe-core regression test.
- **Honesty boundary:** All accuracy numbers above (`40/40` shared unit tests, `6/6` replay tests) are **synthetic/deterministic reference checks**, not demonstrated real-world user predictive accuracy. Real-world accuracy requires longitudinal outcomes over 90+ days of live use.
- **Remaining external release gates:** Independent human disposition of PR #2 AES-GCM nonce review (`discussion_r5106093934`), manual PR #2 merge approval, isolated hosted staging authorization (`render.staging.yaml`, zero-cost free tier, `autoDeployTrigger: "off"`), production secrets & `yearcraft_app` role rotation, and physical-device screen-reader/touch checks.
