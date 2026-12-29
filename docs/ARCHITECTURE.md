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
invalidate the snapshot in the same transaction and cancel outstanding leases.
The server and authenticated reads can claim due work with SKIP LOCKED. Publication
requires the same owner and lease. A failed claim expires after two minutes.
Successful snapshots expire at the next local midnight. Sleep suspends processing.
On restart the worker picks up overdue accounts, coalescing missed days.

The worker polls once per idle minute and waits one second between successful jobs.
This traffic can prevent database autosuspend. Monitor compute hours, queue age
and pool saturation before enabling a continuously running host. No delivery SLA.
Refresh is incremental by account only. Task history is still read per refresh.

Wellness requires a fresh opt-in after migration because previous defaults were
ambiguous. Preference changes invalidate cached output immediately. Journal text
is excluded. Export includes job data without the lease, preferences, feedback
and focus records. Account deletion cascades to the queue.
