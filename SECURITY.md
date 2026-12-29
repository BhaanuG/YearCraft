# Security Policy

## Supported Versions
YearCraft is currently under active initial development on the `main` branch.

## Security Architecture
- **Authentication:** Argon2id password hashing with per-user cryptographic salts.
- **Sessions:** Cryptographically random session tokens stored hashed in PostgreSQL, delivered via `HttpOnly`, `SameSite=Lax` (`Secure` in production) cookies.
- **Authorization:** Strict server-side user-level isolation on all API endpoints and database queries.
- **Data Integrity:** Parameterized SQLx queries, strict input validation, and exact `Decimal` arithmetic for financial records.
- **Transport & Headers:** Content Security Policy (CSP), `X-Content-Type-Options: nosniff`, `X-Frame-Options: DENY`, and restricted CORS.

## Reporting a Vulnerability
Please report security vulnerabilities privately to the repository maintainer rather than opening a public issue.
