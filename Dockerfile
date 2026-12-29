# Stage 1: Build YearCraft (Leptos SSR + WASM bundle)
FROM rustlang/rust:nightly-bookworm AS builder

RUN cargo install cargo-leptos --locked
RUN rustup target add wasm32-unknown-unknown

WORKDIR /app
COPY . .

RUN cargo leptos build --release

# Stage 2: Minimal runtime image
FROM debian:bookworm-slim AS runtime

RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates libssl3 \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY --from=builder /app/target/release/yearcraft-server /app/yearcraft-server
COPY --from=builder /app/target/site /app/site
COPY --from=builder /app/migrations /app/migrations

ENV APP_ENV=production
ENV LEPTOS_SITE_ROOT=/app/site
ENV LEPTOS_SITE_ADDR=0.0.0.0:3000
EXPOSE 3000

CMD ["/app/yearcraft-server"]
