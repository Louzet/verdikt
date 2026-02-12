# ─── Build stage ──────────────────────────────────────────────────────────────

FROM rust:1.85-slim AS builder

RUN apt-get update && apt-get install -y --no-install-recommends \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

# Cache dependencies by building a dummy project first
COPY Cargo.toml Cargo.lock ./
COPY crates/verdikt-core/Cargo.toml crates/verdikt-core/Cargo.toml
COPY crates/verdikt-api/Cargo.toml crates/verdikt-api/Cargo.toml
COPY crates/verdikt-agent/Cargo.toml crates/verdikt-agent/Cargo.toml

RUN mkdir -p crates/verdikt-core/src crates/verdikt-api/src crates/verdikt-agent/src \
    && echo "pub fn dummy() {}" > crates/verdikt-core/src/lib.rs \
    && echo "fn main() {}" > crates/verdikt-api/src/main.rs \
    && echo "fn main() {}" > crates/verdikt-agent/src/main.rs \
    && cargo build --release 2>/dev/null || true \
    && rm -rf crates/

# Build actual source
COPY crates/ crates/
COPY migrations/ migrations/
COPY config/ config/

RUN cargo build --release --bin verdikt-api

# ─── Runtime stage ────────────────────────────────────────────────────────────

FROM debian:bookworm-slim AS runtime

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/*

RUN useradd -r -s /bin/false verdikt

WORKDIR /app

COPY --from=builder /app/target/release/verdikt-api .
COPY config/ config/
COPY migrations/ migrations/

USER verdikt

EXPOSE 8000

CMD ["./verdikt-api"]
