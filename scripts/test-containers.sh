#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

echo "=================================================================="
echo "🐳 1/4 Starting all 6 isolated containers:"
echo "   - hastag-db        (Relational PostgreSQL 16)"
echo "   - hastag-vector-db (Dedicated Vector DB with pgvector HNSW)"
echo "   - hastag-redis     (Redis 7 — OTP Lua, Rate Limit, Cache, PubSub)"
echo "   - hastag-kafka     (Apache Kafka 3.7 KRaft — Outbox Events)"
echo "   - hastag-backend   (Rust Axum API + Outbox Relay Worker)"
echo "   - hastag-frontend  (Expo Web / Nginx Frontend)"
echo "=================================================================="

docker compose -f infra/compose.yaml up -d --build --wait

echo ""
echo "=================================================================="
echo "✅ All 6 containers are healthy:"
docker compose -f infra/compose.yaml ps
echo "=================================================================="

export DATABASE_URL="${DATABASE_URL:-postgres://hastag:hastag_dev_pass@127.0.0.1:5432/hastag}"
export VECTOR_DATABASE_URL="${VECTOR_DATABASE_URL:-postgres://hastag_vec:hastag_vec_pass@127.0.0.1:5433/hastag_vectors}"
export REDIS_URL="${REDIS_URL:-redis://127.0.0.1:6379}"
export KAFKA_BROKERS="${KAFKA_BROKERS:-127.0.0.1:9092}"
export API_URL="${API_URL:-http://127.0.0.1:8080}"
export DEMO_MODE="true"

echo ""
echo "=================================================================="
echo "🧪 2/4 Running Backend Rust Test Suite against live containers..."
echo "=================================================================="
cargo test --manifest-path backend/Cargo.toml

echo ""
echo "=================================================================="
echo "🌱 3/4 Seeding test dataset into containerized stack..."
echo "=================================================================="
SEED_COUNT="${SEED_COUNT:-50}" API_URL="$API_URL" node scripts/seed.mjs

echo ""
echo "=================================================================="
echo "🎭 4/4 Running Playwright E2E against Frontend & Backend containers..."
echo "=================================================================="
USE_CONTAINERS=true API_PORT=8080 FRONTEND_PORT=8081 npx playwright test

echo ""
echo "🎉 Full 6-Container Stack Verification Passed!"
