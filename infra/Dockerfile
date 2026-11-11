# syntax=docker/dockerfile:1
FROM rust:1-bookworm AS chef

# Installed once and reused by the planner/builder stages. BuildKit cache mounts
# keep the crates.io registry warm across rebuilds.
RUN --mount=type=cache,id=cargo-registry,target=/usr/local/cargo/registry \
    --mount=type=cache,id=cargo-git,target=/usr/local/cargo/git \
    cargo install cargo-chef --locked

WORKDIR /build/backend

FROM chef AS planner

COPY backend/ ./
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS builder

# Build the locked Kafka client from source instead of using Debian's older librdkafka.
RUN apt-get update && \
    apt-get install -y --no-install-recommends cmake pkg-config libssl-dev zlib1g-dev && \
    rm -rf /var/lib/apt/lists/*

WORKDIR /build/backend

# Cook dependencies first so source-only changes reuse the cached dependency build.
COPY --from=planner /build/backend/recipe.json recipe.json
RUN --mount=type=cache,id=cargo-registry,target=/usr/local/cargo/registry \
    --mount=type=cache,id=cargo-git,target=/usr/local/cargo/git \
    cargo chef cook --release --locked --no-default-features --features vendored-kafka --recipe-path recipe.json

COPY backend/ ./
RUN --mount=type=cache,id=cargo-registry,target=/usr/local/cargo/registry \
    --mount=type=cache,id=cargo-git,target=/usr/local/cargo/git \
    cargo build --locked --release --no-default-features --features vendored-kafka --bin hastag-api && \
    cp target/release/hastag-api /usr/local/bin/hastag-api

FROM debian:bookworm-slim AS runtime

RUN apt-get update && \
    apt-get install -y --no-install-recommends ca-certificates curl libssl3 zlib1g && \
    rm -rf /var/lib/apt/lists/* && \
    groupadd --system --gid 10001 hastag && \
    useradd --system --uid 10001 --gid hastag --home-dir /app --create-home --shell /usr/sbin/nologin hastag

WORKDIR /app

COPY --from=builder /usr/local/bin/hastag-api /usr/local/bin/hastag-api
COPY --from=builder /build/backend/assets /app/assets

USER hastag:hastag

ENV BIND_ADDR=0.0.0.0:8080 \
    DEMO_MODE=false \
    RUST_LOG=info

EXPOSE 8080

HEALTHCHECK --interval=10s --timeout=3s --start-period=10s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8080/health || exit 1

ENTRYPOINT ["/usr/local/bin/hastag-api"]
