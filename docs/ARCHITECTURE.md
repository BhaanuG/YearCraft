# YearCraft — System Architecture

## 1. Cargo Workspace Structure

```text
YearCraft/
├── Cargo.toml                  # Workspace manifest
├── crates/
│   ├── shared/                 # Shared domain models, DTOs, validation, Decimal types
│   ├── db/                     # SQLx PostgreSQL pool, migrations, repositories
│   ├── server/                 # Axum HTTP server, auth, API routes, SSR integration
│   └── web/                    # Leptos frontend (SSR + WASM hydration), UI components
├── migrations/                 # Version-controlled SQLx migrations
└── docs/                       # Architecture, requirements, progress, deployment
```

## 2. Architectural Principles
- **Monolithic Modular Workspace:** Clean separation between `shared`, `db`, `server`, and `web` without premature microservices.
- **SSR + WASM Hydration:** Leptos renders initial HTML on the server via Axum and hydrates into interactive WebAssembly on the client.
- **Type-Safe Persistence:** SQLx compile-time/runtime checked parameterized queries with PostgreSQL transactions.
- **Zero-Trust Authorization:** Every API handler extracts the authenticated `UserId` from the verified session cookie and scopes all queries by `user_id`.

## Intelligence processing

Migration 20270101000006 creates one intelligence_jobs row per account. Source writes
invalidate affected categories in the same transaction and cancel outstanding leases.
The server and authenticated reads can claim due work with SKIP LOCKED. Publication
requires the same owner and lease. Migration 007 adds 45-second leases renewed every 15 seconds.
Work times out at two minutes. Failed attempts back off from 15 seconds to 16 minutes.
Successful records expire at the next local midnight. Sleep suspends processing.
On restart the worker picks up overdue accounts, coalescing missed days.

The worker polls once per idle minute and waits one second between successful jobs.
This traffic can prevent database autosuspend. Monitor compute hours, queue age
and pool saturation before enabling a continuously running host. No delivery SLA.
Task history is still read on scheduling refreshes. Daily processing covers all categories.
The insights table holds version IDs, evidence and decisions. A confirmed task and its
execution timestamp commit together under the account job lock. Old versions are
pruned after 90 days during publication. Revoked categories lose their records immediately.

Wellness requires a fresh opt-in after migration because previous defaults were
ambiguous. Preference changes invalidate cached output immediately. Journal text
is excluded. Export includes job data without the lease, preferences, feedback
and focus records. Account deletion cascades to the queue.

## Period reviews

Migration 008 captures the most recent closed calendar week (Monday start),
month, quarter and year during successful publication. Local midnight boundaries
are converted separately to UTC. A session counts in the period where it began.
Only non-break sessions with positive recorded minutes and ordered timestamps
count. Completed tasks use completed_at. These snapshots describe the records
available at generation and remain unchanged after later edits. Downtime can
leave gaps. History returns the latest snapshot per period and account export
includes every retained snapshot. Disabling scheduling or global intelligence
removes all period snapshots. The original tasks and sessions remain intact.
