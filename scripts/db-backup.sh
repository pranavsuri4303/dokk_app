#!/usr/bin/env bash
# Back up the Dokk database: one pg_dump custom-format archive holding schema,
# data, and the _sqlx_migrations journal. Prints the archive path.
# Usage: scripts/db-backup.sh [OUT_DIR]   (default: build/backups)
set -euo pipefail
cd "$(dirname "$0")/.."
# shellcheck source=scripts/lib-pg.sh
source scripts/lib-pg.sh

url="${DOKK_DATABASE_URL:-postgres://dokk:dokk_dev_pw@localhost:5433/dokk}"
out_dir="${1:-build/backups}"

umask 077
mkdir -p "$out_dir"
archive="$out_dir/dokk-$(date -u +%Y%m%dT%H%M%SZ).dump"

# Write to a temp name so an interrupted dump never looks like a backup.
pg_run pg_dump "$url" --format=custom --no-owner --no-privileges >"$archive.partial"
pg_archive_ok "$archive.partial" || { echo "db-backup: unreadable archive" >&2; exit 1; }
mv "$archive.partial" "$archive"
echo "$archive"
