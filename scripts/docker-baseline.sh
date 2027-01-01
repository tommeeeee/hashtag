#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

COMPOSE=(-f infra/compose.baseline.yaml)
API_PORT="${BASELINE_API_PORT:-18080}"

docker info >/dev/null

echo "== 1/3 Rust baseline (locked, Cargo only) =="
docker compose "${COMPOSE[@]}" run --rm rust-baseline

echo "== 2/3 JavaScript and mobile baseline =="
docker compose "${COMPOSE[@]}" run --rm js-baseline

echo "== 3/3 SQLite demo API health smoke (paid LLM keys disabled) =="
cleanup() {
  docker compose "${COMPOSE[@]}" rm -sf api-sqlite >/dev/null 2>&1 || true
}
trap cleanup EXIT

docker compose "${COMPOSE[@]}" up -d --build --wait api-sqlite
curl --fail --silent --show-error "http://127.0.0.1:${API_PORT}/health"
echo
