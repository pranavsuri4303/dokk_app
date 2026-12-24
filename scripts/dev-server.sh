#!/usr/bin/env bash
# Run the owned Dokk server against the dev Postgres (make db-up first).
# Loads .env if present; generates a dev JWT secret once (persisted, 0600).
set -euo pipefail
cd "$(dirname "$0")/.."

if [ -f .env ]; then
  set -a
  # shellcheck disable=SC1091
  . ./.env
  set +a
fi

export DOKK_DATABASE_URL="${DOKK_DATABASE_URL:-postgres://dokk:dokk_dev_pw@localhost:5433/dokk}"
export DOKK_BIND="${DOKK_BIND:-127.0.0.1:18080}"

if [ -z "${DOKK_JWT_SECRET:-}" ]; then
  DOKK_JWT_SECRET="$(openssl rand -base64 32)"
  export DOKK_JWT_SECRET
  printf 'DOKK_JWT_SECRET=%s\n' "$DOKK_JWT_SECRET" >>.env
  chmod 600 .env
  echo "generated dev DOKK_JWT_SECRET -> .env (0600); shown once:"
  echo "$DOKK_JWT_SECRET"
fi

exec cargo run -p dokk-server
