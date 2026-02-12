# Verdikt

**Cron management and monitoring SaaS for PHP, Python, and any scheduled job.**

Monitor, alert, and understand your cron jobs. No more silent failures.

## Features (Roadmap)

- **Cron log capture** — Automatically captured and correlated with job executions
- **Performance alerts** — Automatic slow job detection or custom thresholds
- **Flexible notifications** — Grace periods, failure tolerance, multi-channel (email, Slack, webhook)
- **No silent failures** — Schedule-aware monitoring alerts you when a job goes missing
- **Metrics dashboard** — Performance trends with 1 year data retention
- **Multi-server** — Monitor crons across all your servers from one dashboard
- **AI-ready** — Opt-in anonymized data collection for future ML-powered insights

## Tech Stack

| Component   | Technology                                      |
|-------------|------------------------------------------------|
| Language    | Rust (edition 2024, MSRV 1.85)                |
| API         | Axum + Tower                                   |
| Database    | PostgreSQL 16 + TimescaleDB                    |
| ORM         | SQLx (compile-time checked queries)            |
| Auth        | JWT (jsonwebtoken) + Argon2id                  |
| Config      | config crate + TOML files                      |
| Agent       | Standalone binary (clap CLI)                   |
| Logging     | tracing + tracing-subscriber                   |
| Docs        | utoipa (OpenAPI) + Swagger UI                  |
| Quality     | clippy (deny), rustfmt, cargo-deny, cargo-audit |

## Quick Start

### Prerequisites

- Rust 1.85+ (install via [rustup](https://rustup.rs/))
- PostgreSQL 16 (with TimescaleDB)
- Redis 7+
- Docker & Docker Compose (for dev infra)

### Development Setup

```bash
# Clone
git clone https://github.com/Louzet/verdikt.git
cd verdikt

# Start infrastructure
docker compose up -d postgres redis

# Copy and edit environment config
cp .env.example .env

# Run database migrations
cargo install sqlx-cli --no-default-features --features postgres
sqlx migrate run

# Start the API server
cargo run -p verdikt-api

# API is now available at http://localhost:8000
# Swagger UI at http://localhost:8000/swagger-ui
```

### Agent Setup

```bash
# Build the agent
cargo build --release -p verdikt-agent

# Discover existing cron jobs on this system
./target/release/verdikt-agent discover

# Initialize a cron config from existing crontab
./target/release/verdikt-agent init

# Start monitoring
./target/release/verdikt-agent start --api-key YOUR_API_KEY
```

### Quality Checks

```bash
# Format
cargo fmt --all

# Lint (strict)
cargo clippy --workspace --all-targets -- -D warnings

# Tests
cargo test --workspace

# Security audit
cargo install cargo-audit cargo-deny
cargo audit
cargo deny check
```
