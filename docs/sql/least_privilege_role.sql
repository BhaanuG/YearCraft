-- Least-privilege runtime PostgreSQL role for YearCraft (Production)
-- Run as the Neon project owner ONLY via the direct (unpooled) connection.
-- Replace <STRONG_RANDOM_PASSWORD> with a generated secret stored ONLY in
-- your production environment's DATABASE_URL (never commit it).

CREATE ROLE yearcraft_app WITH LOGIN PASSWORD '<STRONG_RANDOM_PASSWORD>';

-- Allow connecting and using the public schema (no CREATE privilege).
GRANT CONNECT ON DATABASE neondb TO yearcraft_app;
GRANT USAGE ON SCHEMA public TO yearcraft_app;
REVOKE CREATE ON SCHEMA public FROM yearcraft_app;

-- Grant strictly DML permissions on application tables and sequences (no DROP/ALTER/TRUNCATE).
GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO yearcraft_app;
GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO yearcraft_app;
REVOKE ALL PRIVILEGES ON TABLE _sqlx_migrations FROM yearcraft_app;
GRANT SELECT ON TABLE _sqlx_migrations TO yearcraft_app;

-- Ensure future tables and sequences created by migrations inherit least-privilege access.
ALTER DEFAULT PRIVILEGES IN SCHEMA public
    GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO yearcraft_app;
ALTER DEFAULT PRIVILEGES IN SCHEMA public
    GRANT USAGE, SELECT ON SEQUENCES TO yearcraft_app;
