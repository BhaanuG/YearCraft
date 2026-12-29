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
