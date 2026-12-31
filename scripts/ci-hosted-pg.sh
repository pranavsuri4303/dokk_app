#!/usr/bin/env bash
# Start an ephemeral pgvector on GitHub-hosted fallback runners and export
# disposable CI database URLs. No-op when DOKK_TEST_DATABASE_URL is already set.
# Never prints passwords.
set -euo pipefail

if [[ -n "${DOKK_TEST_DATABASE_URL:-}" && -n "${DOKK_SMOKE_DATABASE_URL:-}" && -n "${DOKK_DRILL_DATABASE_URL:-}" ]]; then
  echo "ci-hosted-pg: database URLs already set"
  exit 0
fi

command -v docker >/dev/null 2>&1 || {
  echo "ci-hosted-pg: docker is required on the hosted fallback runner" >&2
  exit 1
}

name="${DOKK_PG_CONTAINER:-dokk-ci-pg}"
if ! docker inspect "$name" >/dev/null 2>&1; then
  docker run -d --name "$name" \
    -e POSTGRES_USER=dokk \
    -e POSTGRES_PASSWORD=dokk_dev_pw \
    -e POSTGRES_DB=dokk \
    -p 5433:5432 \
    pgvector/pgvector:pg16 >/dev/null
fi

for _ in $(seq 1 30); do
  if docker exec "$name" pg_isready -U dokk -d dokk >/dev/null 2>&1; then
    break
  fi
  sleep 1
done
docker exec "$name" pg_isready -U dokk -d dokk >/dev/null

base="postgres://dokk:dokk_dev_pw@127.0.0.1:5433"
if [[ -n "${GITHUB_ENV:-}" ]]; then
  {
    echo "DOKK_TEST_DATABASE_URL=${base}/dokk_test"
    echo "DOKK_SMOKE_DATABASE_URL=${base}/dokk_smoke"
    echo "DOKK_DRILL_DATABASE_URL=${base}/dokk_drill"
    echo "DOKK_DATABASE_URL=${base}/dokk_test"
  } >> "$GITHUB_ENV"
fi
export DOKK_TEST_DATABASE_URL="${base}/dokk_test"
export DOKK_SMOKE_DATABASE_URL="${base}/dokk_smoke"
export DOKK_DRILL_DATABASE_URL="${base}/dokk_drill"
echo "ci-hosted-pg: ready"
