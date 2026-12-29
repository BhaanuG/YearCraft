# AGENTS.md — YearCraft Engineering Guidelines

## Stack & Architecture
- **Full-Stack Rust:** Leptos (SSR + WASM hydration) + Axum + Tokio + SQLx + PostgreSQL.
- **No Node/React/Next.js replacements** without explicit approval.
- **Exact Decimal Arithmetic:** All financial calculations must use `rust_decimal::Decimal` (never `f32`/`f64`).

## Storage & Environment Rules (Windows 11)
- Keep all source code inside `D:\My Projects\YearCraft`.
- Keep Rust toolchains, cargo cache, and build artifacts on `D:` (`CARGO_HOME`, `RUSTUP_HOME`, `CARGO_TARGET_DIR`).
- Never commit `.env`, private reference PDFs (`*.pdf`), database dumps, or compiled binaries.

## Security Rules
- Hash passwords with **Argon2id**.
- Use `HttpOnly`, `SameSite=Lax` (and `Secure` in production) session cookies.
- Enforce server-side authorization and user-level data isolation (`user_id = $1`) on every query.
- Validate all inputs and file uploads; never expose secrets to WASM/frontend bundles.

## Validation Before Every Commit
- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`
- `git diff --check`
