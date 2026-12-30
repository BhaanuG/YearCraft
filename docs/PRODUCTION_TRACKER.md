# YearCraft — Production Implementation Tracker

Last updated: 2026-12-30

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
| 4.3 | Calendar | In Progress | Split month grid + daily agenda persisted in Neon. Task deadlines / goal milestones calendar overlay queued next. |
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
| 8 | Performance & Release Build | Verified (Dev/WASM) | Release `yearcraft-web.wasm` verified at `1.52 MB` (`opt-level = 'z'`, LTO, `panic = "abort"`) — 40x smaller than `61.7 MB` debug WASM. |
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
| P3 and P4 | Pending | Browser journeys, accessibility, offline recovery and load testing required before release. |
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