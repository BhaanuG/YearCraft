# YearCraft — Deployment & Free-Tier Sustainability

## Local Development (Windows 11)
Keep source in `D:\My Projects\YearCraft` and Rust toolchains/cache/target on `D:` (`CARGO_HOME`, `RUSTUP_HOME`, `CARGO_TARGET_DIR`).

```powershell
cargo leptos build --release
cargo run -p yearcraft-server
```

Release WASM builds (`profile.wasm-release`, `opt-level = 'z'`, `lto = true`, `panic = "abort"`) produce a **~1.52 MB** `yearcraft-web.wasm` bundle (40x smaller than debug WASM).

## External Services (Zero-Cost Non-Commercial)
- **Database:** Neon PostgreSQL (`DATABASE_URL`). Apply least-privilege runtime role from `docs/sql/least_privilege_role.sql` before public launch.
- **Weather & Geocoding:** Open-Meteo (`api.open-meteo.com/v1/forecast`, `geocoding-api.open-meteo.com/v1/search`) — no API key required for eligible free non-commercial use. Attribution displayed in Settings. Protected by server 20-min weather cache, 24-hour geocode cache, in-flight request deduplication, and `429` cooldown backoff.

## Production Hosting Readiness
- `Dockerfile` and GitHub Actions CI workflows exist in the repository.
- **Do not purchase infrastructure or deploy without explicit user approval.**
- Before public launch: rotate DB credentials, set `COOKIE_SECURE=true`, configure OAuth/SMTP keys only if enabling social sign-in or email recovery, and verify Open-Meteo non-commercial compliance.
