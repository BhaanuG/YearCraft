# Stage 1: Build YearCraft (Leptos SSR + WASM bundle)
FROM rust:bookworm AS builder

RUN cargo install wasm-bindgen-cli --version 0.2.131 --locked
RUN rustup target add wasm32-unknown-unknown

WORKDIR /app
COPY . .

RUN cargo build --locked --profile wasm-release -p yearcraft-web --target wasm32-unknown-unknown --no-default-features --features hydrate && \
    wasm-bindgen target/wasm32-unknown-unknown/wasm-release/yearcraft_web.wasm --target web --out-name yearcraft-web --out-dir target/site/pkg && \
    cargo build --locked --release -p yearcraft-server

# Stage 2: Minimal runtime image
FROM debian:bookworm-slim AS runtime

RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates libssl3 \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY --from=builder /app/target/release/yearcraft-server /app/yearcraft-server
COPY --from=builder /app/target/site /app/site
COPY --from=builder /app/migrations /app/migrations

ENV APP_ENV=production
ENV LEPTOS_OUTPUT_NAME=yearcraft-web
ENV LEPTOS_SITE_ROOT=/app/site
ENV LEPTOS_SITE_ADDR=0.0.0.0:3000
EXPOSE 3000
USER 65532:65532

CMD ["/app/yearcraft-server"]
