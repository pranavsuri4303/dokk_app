#!/usr/bin/env bash
# Backup/restore drill (plan P2.5): seed a scratch database through the real
# server, back it up, restore into a second scratch database, boot the server
# on the restored copy (migrations re-validate their checksums), and prove the
# data survived. Never touches the database named in DOKK_DATABASE_URL — that
# URL only supplies the server and credentials. Synthetic data only.
set -euo pipefail
cd "$(dirname "$0")/.."
# shellcheck source=scripts/lib-pg.sh
source scripts/lib-pg.sh

command -v cargo >/dev/null 2>&1 || {
  # shellcheck disable=SC1091
  source "$HOME/.cargo/env"
}
command -v jq >/dev/null 2>&1 || { echo "jq is required" >&2; exit 1; }

ADMIN_URL="${DOKK_DATABASE_URL:-postgres://dokk:dokk_dev_pw@localhost:5433/dokk}"
SRC_URL="$(pg_url_with_db "$ADMIN_URL" dokk_drill_src)"
DST_URL="$(pg_url_with_db "$ADMIN_URL" dokk_drill_dst)"
export DOKK_BIND="${DOKK_DRILL_BIND:-127.0.0.1:18091}"
export DOKK_JWT_SECRET="${DOKK_JWT_SECRET:-ci-drill-jwt-secret-material-at-least-256-bits!!}"
BASE="http://$DOKK_BIND"
EMAIL="drill@test.local"
PASS="drillpass123"
TITLE="restore drill chat"

WORK="$(mktemp -d)"
SERVER_PID=""
stop_server() {
  if [ -n "$SERVER_PID" ]; then
    kill "$SERVER_PID" 2>/dev/null || true
    wait "$SERVER_PID" 2>/dev/null || true
    SERVER_PID=""
  fi
}
drop_scratch() {
  pg_run psql "$ADMIN_URL" -q -c 'DROP DATABASE IF EXISTS dokk_drill_src' \
    -c 'DROP DATABASE IF EXISTS dokk_drill_dst' >/dev/null
}
cleanup() {
  stop_server
  drop_scratch || true
  rm -rf "$WORK"
}
trap cleanup EXIT

boot() {
  DOKK_DATABASE_URL="$1" "$BIN" &
  SERVER_PID=$!
  for ((i = 0; i < 30; i++)); do
    curl -sf "$BASE/health" >/dev/null 2>&1 && return 0
    kill -0 "$SERVER_PID" 2>/dev/null || { echo "restore-drill: server exited during boot" >&2; return 1; }
    sleep 1
  done
  echo "restore-drill: server did not become healthy" >&2
  return 1
}

# Row count per public table plus the migration journal: the restore must reproduce both exactly.
fingerprint() {
  pg_run psql "$1" -v ON_ERROR_STOP=1 -At \
    -c "SELECT table_name || '=' || (xpath('/row/c/text()', query_to_xml(format('SELECT count(*) AS c FROM public.%I', table_name), false, true, '')))[1]::text FROM information_schema.tables WHERE table_schema = 'public' ORDER BY table_name" \
    -c "SELECT version || ':' || encode(checksum, 'hex') || ':' || success FROM _sqlx_migrations ORDER BY version"
}

if [[ -n "${DOKK_SERVER_BIN:-}" ]]; then
  BIN="$DOKK_SERVER_BIN"
  [[ -x "$BIN" ]] || { echo "restore-drill: DOKK_SERVER_BIN is not executable" >&2; exit 1; }
else
  echo "=== building dokk-server ==="
  cargo build -p dokk-server
  BIN="${CARGO_TARGET_DIR:-target}/debug/dokk-server"
fi

echo "=== seed: fresh source database ==="
drop_scratch
pg_run psql "$ADMIN_URL" -q -v ON_ERROR_STOP=1 -c 'CREATE DATABASE dokk_drill_src' -c 'CREATE DATABASE dokk_drill_dst'
boot "$SRC_URL"
curl -sf -X POST "$BASE/api/v1/auths/signup" -H 'Content-Type: application/json' \
  -d "{\"email\":\"$EMAIL\",\"name\":\"Drill\",\"password\":\"$PASS\"}" | jq -e '.token' >/dev/null
TOKEN=$(curl -sf -X POST "$BASE/api/v1/auths/signin" -H 'Content-Type: application/json' \
  -d "{\"email\":\"$EMAIL\",\"password\":\"$PASS\"}" | jq -r '.token')
KEY=$(curl -sf -X POST "$BASE/api/v1/auths/api_keys" -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' -d '{"name":"drill"}' | jq -r '.key')
CHAT_ID=$(curl -sf -X POST "$BASE/api/v1/chats/new" -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d "{\"chat\":{\"title\":\"$TITLE\",\"history\":{\"messages\":{},\"currentId\":null}}}" | jq -r '.id')
[ -n "$CHAT_ID" ] && [ "$CHAT_ID" != "null" ]
stop_server
fingerprint "$SRC_URL" >"$WORK/src.fp"

echo "=== backup ==="
ARCHIVE="$(DOKK_DATABASE_URL="$SRC_URL" scripts/db-backup.sh "$WORK")"

echo "=== restore into an empty database ==="
DOKK_DATABASE_URL="$DST_URL" scripts/db-restore.sh "$ARCHIVE"
# Refusing to overwrite without --clean is the guard against restoring over live data.
if DOKK_DATABASE_URL="$DST_URL" scripts/db-restore.sh "$ARCHIVE" 2>/dev/null; then
  echo "restore-drill: restore over a populated database must require --clean" >&2
  exit 1
fi

echo "=== verify: rows, migration journal, schema snapshot ==="
fingerprint "$DST_URL" >"$WORK/dst.fp"
diff -u "$WORK/src.fp" "$WORK/dst.fp"
grep -q '^users=1$' "$WORK/dst.fp"
python3 scripts/check-schema-snapshot.py --database-url "$DST_URL"

echo "=== verify: server boots on the restored copy and serves the seeded data ==="
boot "$DST_URL"
TOKEN=$(curl -sf -X POST "$BASE/api/v1/auths/signin" -H 'Content-Type: application/json' \
  -d "{\"email\":\"$EMAIL\",\"password\":\"$PASS\"}" | jq -r '.token')
curl -sf "$BASE/api/v1/auths/me" -H "Authorization: Bearer $KEY" | jq -e ".email == \"$EMAIL\"" >/dev/null
curl -sf "$BASE/api/v1/chats/$CHAT_ID" -H "Authorization: Bearer $TOKEN" | jq -e ".title == \"$TITLE\"" >/dev/null
[ "$(curl -s -o /dev/null -w '%{http_code}' -X POST "$BASE/api/v1/auths/signup" \
  -H 'Content-Type: application/json' \
  -d '{"email":"second@test.local","name":"Second","password":"drillpass123"}')" = "200" ]
stop_server

echo "=== rollback path: --clean restore over the populated database ==="
DOKK_DATABASE_URL="$DST_URL" scripts/db-restore.sh --clean "$ARCHIVE"
fingerprint "$DST_URL" >"$WORK/dst2.fp"
diff -u "$WORK/src.fp" "$WORK/dst2.fp"

echo "=== restore-drill: ALL PASSED ==="
