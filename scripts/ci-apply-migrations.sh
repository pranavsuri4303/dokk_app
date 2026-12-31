#!/usr/bin/env bash
# Apply migrations by booting the already-built dokk-server, then stop it.
# The server runs sqlx migrations on startup. Never prints secrets or URLs.
set -euo pipefail
cd "$(dirname "$0")/.."

bin="${DOKK_SERVER_BIN:?set DOKK_SERVER_BIN}"
url="${DOKK_MIGRATE_DATABASE_URL:-${DOKK_TEST_DATABASE_URL:-}}"
[[ -x "$bin" ]] || { echo "ci-apply-migrations: server binary is not executable" >&2; exit 1; }
[[ -n "$url" ]] || { echo "ci-apply-migrations: set DOKK_MIGRATE_DATABASE_URL" >&2; exit 1; }

jwt="${DOKK_JWT_SECRET:-}"
if [[ -z "$jwt" ]]; then
  jwt="$(openssl rand -hex 32)"
fi
if [[ -n "${GITHUB_ACTIONS:-}" ]]; then
  printf '::add-mask::%s\n' "$jwt"
fi

port=$((19001 + ${GITHUB_RUN_ID:-0} % 400))
bind="127.0.0.1:${port}"
log="$(mktemp)"
DOKK_DATABASE_URL="$url" DOKK_BIND="$bind" DOKK_JWT_SECRET="$jwt" "$bin" >"$log" 2>&1 &
pid=$!
stop_server() {
  kill "$pid" 2>/dev/null || true
  wait "$pid" 2>/dev/null || true
  rm -f "$log"
}

for _ in $(seq 1 40); do
  if curl -sf "http://${bind}/health" >/dev/null 2>&1; then
    stop_server
    echo "ci-apply-migrations: migrations applied"
    exit 0
  fi
  if ! kill -0 "$pid" 2>/dev/null; then
    stop_server
    echo "ci-apply-migrations: server exited before health" >&2
    exit 1
  fi
  sleep 1
done
stop_server
echo "ci-apply-migrations: server did not become healthy" >&2
exit 1
