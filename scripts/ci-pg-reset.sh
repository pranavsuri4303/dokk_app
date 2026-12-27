#!/usr/bin/env bash
# Drop and recreate the database named in a Postgres URL, then enable pgvector.
# Used by self-hosted CI so each job starts from an empty schema. Never prints
# the URL or password.
set -euo pipefail
cd "$(dirname "$0")/.."
# shellcheck source=scripts/lib-pg.sh
source scripts/lib-pg.sh

url="${1:-${DOKK_TEST_DATABASE_URL:-${DOKK_DATABASE_URL:-}}}"
if [[ -z "$url" ]]; then
  echo "ci-pg-reset: set DOKK_TEST_DATABASE_URL or DOKK_DATABASE_URL" >&2
  exit 1
fi

re='^postgres(ql)?://[^/]+/([^?]+)'
if ! [[ "$url" =~ $re ]]; then
  echo "ci-pg-reset: URL must include a database name" >&2
  exit 1
fi
db="${BASH_REMATCH[2]}"
if [[ ! "$db" =~ ^[A-Za-z_][A-Za-z0-9_]*$ ]]; then
  echo "ci-pg-reset: refusing unsafe database name" >&2
  exit 1
fi

admin_url="$(pg_url_with_db "$url" postgres)"
pg_run psql "$admin_url" -v ON_ERROR_STOP=1 -q \
  -c "SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname = '$db' AND pid <> pg_backend_pid()" \
  -c "DROP DATABASE IF EXISTS $db" \
  -c "CREATE DATABASE $db"
pg_run psql "$url" -v ON_ERROR_STOP=1 -q -c 'CREATE EXTENSION IF NOT EXISTS vector'
echo "ci-pg-reset: $db ready"
