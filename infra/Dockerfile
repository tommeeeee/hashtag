FROM rust:1-bookworm AS builder

# Build the locked Kafka client from source instead of using Debian's older librdkafka.
RUN apt-get update && \
    apt-get install -y --no-install-recommends cmake pkg-config libssl-dev zlib1g-dev && \
    rm -rf /var/lib/apt/lists/*

WORKDIR /build/backend

# Copy source and build
COPY backend/ ./
RUN --mount=type=cache,id=cargo-registry,target=/usr/local/cargo/registry \
    --mount=type=cache,id=cargo-target,target=/build/backend/target \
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

USER hastag:hastag

ENV BIND_ADDR=0.0.0.0:8080 \
    DEMO_MODE=false \
    RUST_LOG=info

EXPOSE 8080

HEALTHCHECK --interval=10s --timeout=3s --start-period=10s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8080/health || exit 1

ENTRYPOINT ["/usr/local/bin/hastag-api"]
