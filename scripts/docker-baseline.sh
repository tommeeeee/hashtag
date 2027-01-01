#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

PROJECT_NAME="hashtag-baseline-$(date +%s)-$$"
COMPOSE=(-p "$PROJECT_NAME" -f infra/compose.baseline.yaml)

docker info >/dev/null

cleanup() {
  docker compose "${COMPOSE[@]}" down --volumes --remove-orphans >/dev/null 2>&1 || true
}
trap cleanup EXIT

echo "== 1/3 Rust baseline (locked, Cargo only) =="
docker compose "${COMPOSE[@]}" run --rm rust-baseline

echo "== 2/3 JavaScript and mobile baseline =="
docker compose "${COMPOSE[@]}" run --rm js-baseline

echo "== 3/3 SQLite demo API health smoke (paid LLM keys disabled) =="
docker compose "${COMPOSE[@]}" up -d --build --wait api-sqlite
API_ADDRESS="$(docker compose "${COMPOSE[@]}" port api-sqlite 8080)"
curl --fail --silent --show-error "http://${API_ADDRESS}/health"
echo
