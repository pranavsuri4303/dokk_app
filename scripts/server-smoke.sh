#!/usr/bin/env bash
# End-to-end HTTP smoke for the owned Dokk server — the deterministic merge gate.
# Boots the binary against a reachable Postgres (make db-up locally; CI service
# container), exercises signup/signin/API-key auth and the full PKCE flow, and
# exits non-zero on any failure. Synthetic test data only — no real secrets.
set -euo pipefail
cd "$(dirname "$0")/.."

command -v cargo >/dev/null 2>&1 || {
  # shellcheck disable=SC1091
  source "$HOME/.cargo/env"
}
command -v jq >/dev/null 2>&1 || { echo "jq is required" >&2; exit 1; }

BASE="${DOKK_SMOKE_BASE:-http://127.0.0.1:18080}"
export DOKK_DATABASE_URL="${DOKK_DATABASE_URL:-postgres://dokk:dokk_dev_pw@localhost:5433/dokk}"
export DOKK_BIND="${DOKK_BIND:-127.0.0.1:18080}"
export DOKK_JWT_SECRET="${DOKK_JWT_SECRET:-ci-smoke-jwt-secret-material-at-least-256-bits!!}"

if [[ -n "${DOKK_SERVER_BIN:-}" ]]; then
  BIN="$DOKK_SERVER_BIN"
  [[ -x "$BIN" ]] || { echo "server-smoke: DOKK_SERVER_BIN is not executable" >&2; exit 1; }
else
  echo "=== building dokk-server ==="
  cargo build -p dokk-server
  BIN="${CARGO_TARGET_DIR:-target}/debug/dokk-server"
fi

SERVER_PID=""
cleanup() {
  if [ -n "$SERVER_PID" ]; then kill "$SERVER_PID" 2>/dev/null || true; fi
}
trap cleanup EXIT

echo "=== booting ==="
"$BIN" &
SERVER_PID=$!
for ((i = 0; i < 30; i++)); do
  curl -sf "$BASE/health" >/dev/null 2>&1 && break
  sleep 1
done
curl -sf "$BASE/health" | jq -e '.status == "ok"' >/dev/null

JAR="$(mktemp)"
EMAIL="smoke@test.local"
PASS="testpass123"

echo "--- signup (first user becomes admin) ---"
curl -sf -X POST "$BASE/api/v1/auths/signup" -H 'Content-Type: application/json' \
  -d "{\"email\":\"$EMAIL\",\"name\":\"Smoke\",\"password\":\"$PASS\"}" | jq -e '.token' >/dev/null

echo "--- signin (sets browser session cookie) ---"
TOKEN=$(curl -sf -c "$JAR" -X POST "$BASE/api/v1/auths/signin" -H 'Content-Type: application/json' \
  -d "{\"email\":\"$EMAIL\",\"password\":\"$PASS\"}" | jq -r '.token')

echo "--- /me with bearer JWT ---"
curl -sf "$BASE/api/v1/auths/me" -H "Authorization: Bearer $TOKEN" | jq -e ".email == \"$EMAIL\"" >/dev/null

echo "--- API key: create -> auth -> revoke -> rejected ---"
KEYJSON=$(curl -sf -X POST "$BASE/api/v1/auths/api_keys" -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' -d '{"name":"smoke"}')
KEY=$(printf '%s' "$KEYJSON" | jq -r '.key')
KID=$(printf '%s' "$KEYJSON" | jq -r '.id')
curl -sf "$BASE/api/v1/auths/me" -H "Authorization: Bearer $KEY" | jq -e '.email' >/dev/null
curl -sf -X DELETE "$BASE/api/v1/auths/api_keys/$KID" -H "Authorization: Bearer $TOKEN" >/dev/null
[ "$(curl -s -o /dev/null -w '%{http_code}' "$BASE/api/v1/auths/me" -H "Authorization: Bearer $KEY")" = "401" ]

echo "--- PKCE: request -> authorize -> exchange -> refresh -> replay rejected ---"
VERIFIER="dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"
CHALLENGE="E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
STATE="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
REDIRECT="http://127.0.0.1:9999/cb"
SID=$(curl -sf -X POST "$BASE/api/v1/auths/sessions/requests" -H 'Content-Type: application/json' \
  -d "{\"name\":\"smoke\",\"redirect_uri\":\"$REDIRECT\",\"state\":\"$STATE\",\"code_challenge\":\"$CHALLENGE\"}" | jq -r '.session_id')
LOC=$(curl -s -o /dev/null -w '%{redirect_url}' -b "$JAR" -X POST \
  "$BASE/api/v1/auths/sessions/$SID/authorize" \
  -H 'Content-Type: application/x-www-form-urlencoded' -d 'action=approve')
CODE=$(printf '%s' "$LOC" | sed -n 's/.*[?&]code=\([^&]*\).*/\1/p')
[ -n "$CODE" ]
EXCH=$(curl -sf -X POST "$BASE/api/v1/auths/sessions/exchange" -H 'Content-Type: application/json' \
  -d "{\"session_id\":\"$SID\",\"code\":\"$CODE\",\"code_verifier\":\"$VERIFIER\",\"redirect_uri\":\"$REDIRECT\"}")
printf '%s' "$EXCH" | jq -e '.token and .refresh_token' >/dev/null
REFRESH=$(printf '%s' "$EXCH" | jq -r '.refresh_token')
curl -sf -X POST "$BASE/api/v1/auths/sessions/refresh" -H 'Content-Type: application/json' \
  -d "{\"refresh_token\":\"$REFRESH\"}" | jq -e '.token' >/dev/null
[ "$(curl -s -o /dev/null -w '%{http_code}' -X POST "$BASE/api/v1/auths/sessions/refresh" \
  -H 'Content-Type: application/json' -d "{\"refresh_token\":\"$REFRESH\"}")" = "401" ]

echo "--- completion: auth gate (401) ---"
[ "$(curl -s -o /dev/null -w '%{http_code}' -X POST "$BASE/api/chat/completions" \
  -H 'Content-Type: application/json' \
  -d '{"model":"m","messages":[{"role":"user","content":"hi"}],"id":"r1","stream":true}')" = "401" ]

echo "--- completion: unknown model (404) ---"
[ "$(curl -s -o /dev/null -w '%{http_code}' -X POST "$BASE/api/chat/completions" \
  -H "Authorization: Bearer $TOKEN" -H 'Content-Type: application/json' \
  -d '{"model":"no-such-model","messages":[{"role":"user","content":"hi"}],"id":"r1","stream":true}')" = "404" ]

echo "--- completion: missing id rejected (4xx) ---"
CODE=$(curl -s -o /dev/null -w '%{http_code}' -X POST "$BASE/api/chat/completions" \
  -H "Authorization: Bearer $TOKEN" -H 'Content-Type: application/json' \
  -d '{"model":"m","messages":[{"role":"user","content":"hi"}],"stream":true}')
[ "$CODE" -ge 400 ] && [ "$CODE" -lt 500 ]

echo "--- completion: model create + provider resolution (502 no provider) ---"
curl -sf -X POST "$BASE/api/v1/models/create" -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"id":"smoke-model","name":"Smoke Model","base_model_id":"gpt-4"}' >/dev/null
[ "$(curl -s -o /dev/null -w '%{http_code}' -X POST "$BASE/api/chat/completions" \
  -H "Authorization: Bearer $TOKEN" -H 'Content-Type: application/json' \
  -d '{"model":"smoke-model","messages":[{"role":"user","content":"hi"}],"id":"r1","stream":true}')" = "502" ]

echo "--- second signup stays open ---"
[ "$(curl -s -o /dev/null -w '%{http_code}' -X POST "$BASE/api/v1/auths/signup" \
  -H 'Content-Type: application/json' \
  -d '{"email":"second@test.local","name":"Second","password":"testpass123"}')" = "200" ]

rm -f "$JAR"
echo "=== server-smoke: ALL PASSED ==="
