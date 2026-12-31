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
| Habits and wellness | Ordered routines, rolling targets, amounts, skips, rest days, calendar gap prompts, account export | Independent selection and deletion of health history remains open. An optional local time gates the daily briefing prompt on load. It does not trigger a background alarm. |
| Finance | Transfer and debt balances, CSV preview, reserve checks, one ledger currency and retry protection | Principal only. No automated interest or financial transfers outside the app. |
| Knowledge and journey | Journal revisions, linked notes, goal pins, actual milestones, leap-day edits | Journal drafts require an online save. Time capsules and user-curated timeline remain open. |
| Setup and offline | Optional Home setup and visibility, session-bound encrypted note queue, Focus timer | No offline cold start, global offline queue or cross-device offline merge. Navigation-wide visibility needs agreement with the shared interface owner. |
| Release | Authentication, disposable PostgreSQL checks, browser automation and CodeQL | Inspect current run artifacts, manual screen reader behavior, contrast, touch and physical devices. No production deployment. |

Task series use the prior due date as the anchor. Completing a dated repeating task creates one next occurrence, preserving project, goal, priority and estimate. Overdue series advance one occurrence at a time. Reopening retains the successor. Existing free-text notes never activate a series. Today offers a cancellable pending delete before permanent confirmation. See migration 22 and tests/insights.cjs.
### P3 integration evidence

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
Migration 29 stores principal snapshots and completed movements in the account currency. Recording transfers or principal repayments updates both balances in one transaction and preserves the source reserve. Retry IDs identify one movement per user. Neither movement is income or an expense. No bank connection, scheduled debit, amortization or interest calculation. Enter expected payments separately as bills. Net balance assumes account snapshots exclude savings and the debt has not already been counted as a negative account. The cash plan shows 20 recent movements and the account export includes the full ledger.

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
Migration 33 stores hidden overview sections on the owner's preferences. The optional setup guide links existing goal, working-hours, currency, timezone and consent workflows. Saving choices completes setup without changing consent or adding records. Hiding Journal suppresses the dashboard excerpt. This is a display preference, not an authorization boundary. Shared navigation and companion interfaces are unchanged. Global module hiding remains separate. Browser coverage checks keyboard selection, reload, invalid names and continued explicit private search.


### P3 integration checks
- [Encrypted recovery CI](https://github.com/BhaanuG/YearCraft/actions/runs/52856925421) and [CodeQL](https://github.com/BhaanuG/YearCraft/actions/runs/52856925438) passed. The browser test interrupts a response after commit, reloads the same tab, retries and rejects a stale edit.
- [Optional setup CI](https://github.com/BhaanuG/YearCraft/actions/runs/52858335206) and [CodeQL](https://github.com/BhaanuG/YearCraft/actions/runs/52858335202) passed. The browser uses keyboard input under reduced motion and verifies Home choices after reload.
- The account export now includes health and mood logs, target settings and wellness reminders, and fails on read errors instead of substituting empty lists. The export is not an atomic snapshot across concurrent changes. Browser regression checks cover exported notes, milestones in learning records, measured habits, movements and denial of access after deletion. The disposable database test uses equal record IDs across two accounts and checks note, learning record and step counts before and after deleting each test account. Manual assistive technology and device checks remain open.


### Personal dates and preparation
Home offers annual reminders for birthdays, anniversaries, expiries, warranties and renewals, plus shopping, travel and household checklists. Preview dates before committing. February 29 maps to February 28 in non-leap years. A lead time or checklist creates an ordinary dated preparation task with optional subtasks. One transaction creates the events and tasks. Existing import IDs prevent duplicate retries while reminders remain. Changes and deletion apply to individual records, with no ongoing series or bank connection. No contact database, document storage or background delivery is implied.
