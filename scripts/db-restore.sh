#!/usr/bin/env bash
# Restore a db-backup.sh archive into DOKK_DATABASE_URL.
# Refuses a database that already has tables unless --clean is given, which
# drops the archived objects first (the rollback path; stop the server before).
# Usage: scripts/db-restore.sh [--clean] ARCHIVE
set -euo pipefail
cd "$(dirname "$0")/.."
# shellcheck source=scripts/lib-pg.sh
source scripts/lib-pg.sh

clean=0
if [ "${1:-}" = "--clean" ]; then
  clean=1
  shift
fi
archive="${1:?usage: db-restore.sh [--clean] ARCHIVE}"
[ -f "$archive" ] || { echo "db-restore: no such archive: $archive" >&2; exit 1; }
url="${DOKK_DATABASE_URL:?db-restore: set DOKK_DATABASE_URL to the restore target}"

tables="$(pg_run psql "$url" -v ON_ERROR_STOP=1 -Atc \
  "SELECT count(*) FROM information_schema.tables WHERE table_schema = 'public'")"
flags=(--no-owner --no-privileges --exit-on-error --single-transaction)
if [ "$tables" != "0" ]; then
  if [ "$clean" != "1" ]; then
    echo "db-restore: target has $tables table(s); pass --clean to replace them" >&2
    exit 1
  fi
  flags+=(--clean --if-exists)
fi

pg_run pg_restore "$url" "${flags[@]}" <"$archive"
echo "db-restore: restored $archive"
