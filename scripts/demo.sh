#!/usr/bin/env bash
# Boot the Wave 3 demo: dev Postgres + owned server + SvelteKit web app.
set -euo pipefail
cd "$(dirname "$0")/.."

echo "==> Resetting dev Postgres (fresh demo: signup enabled, demo models seeded)…"
docker-compose -f docker-compose.dev.yml down -v
docker-compose -f docker-compose.dev.yml up -d --wait

echo "==> Starting dokk-server on http://127.0.0.1:18080 …"
./scripts/dev-server.sh &
SERVER_PID=$!

cleanup() {
  kill "$SERVER_PID" "$WEB_PID" 2>/dev/null || true
}
trap cleanup EXIT INT TERM

for _ in $(seq 1 60); do
  if curl -sf http://127.0.0.1:18080/health >/dev/null 2>&1; then
    break
  fi
  sleep 0.5
done

echo "==> Starting the web app on http://127.0.0.1:5173 …"
(cd web && npm run dev -- --host 127.0.0.1) &
WEB_PID=$!

cat <<'EOF'

  ┌─────────────────────────────────────────────────────────────┐
  │  Dokk Wave 3 demo is running                                │
  │                                                             │
  │  Web UI:  http://127.0.0.1:5173                             │
  │  Server:  http://127.0.0.1:18080                            │
  └─────────────────────────────────────────────────────────────┘

  Demo checklist (see docs/demo-checklist.md):
    1. Sign up (the first account becomes admin).
    2. Pick "Demo Assistant (offline)" → send a message → streamed reply
       (no network/API key needed).
    3. Pick "Demo ACP Agent" → send a message → the agent streams, raises a
       tool call, and shows an "Approval needed" card.
       Allow once → the tool completes. Try Reject on a second message.
  Press Ctrl-C to stop.

EOF

wait
