#!/usr/bin/env bash
# Export DOKK_MIGRATE_DATABASE_URL as the same server as DOKK_TEST_DATABASE_URL
# with database dokk_ci_migrate. Never prints the URL.
set -euo pipefail
cd "$(dirname "$0")/.."
# shellcheck source=scripts/lib-pg.sh
source scripts/lib-pg.sh

: "${DOKK_TEST_DATABASE_URL:?set DOKK_TEST_DATABASE_URL}"
url="$(pg_url_with_db "$DOKK_TEST_DATABASE_URL" dokk_ci_migrate)"
if [[ -n "${GITHUB_ACTIONS:-}" ]]; then
  printf '::add-mask::%s\n' "$url"
fi
if [[ -n "${GITHUB_ENV:-}" ]]; then
  echo "DOKK_MIGRATE_DATABASE_URL=$url" >> "$GITHUB_ENV"
fi
echo "ci-migrate-db: migrate database name set"
