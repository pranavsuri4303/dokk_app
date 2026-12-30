#!/usr/bin/env bash
# On-host daily Dokk database backup with retention. Installed by
# scripts/provision-linux-host.sh to /usr/local/sbin/dokk-backup (0755 root:root)
# and driven by deploy/dokk-backup.timer.
#
# Dumps DOKK_DATABASE_URL (from /etc/dokk/dokk.env) to
# /var/backups/dokk/daily/dokk-<UTC>.dump and keeps 14 daily dumps. On Sundays it
# copies the newest dump to weekly/ and keeps 4 weekly copies.
#
# Secrets: the database URL is passed via the PGDATABASE environment variable,
# never on argv, and is never printed (R9).
set -euo pipefail

BACKUP_ROOT="${DOKK_BACKUP_ROOT:-/var/backups/dokk}"
DAILY="$BACKUP_ROOT/daily"
WEEKLY="$BACKUP_ROOT/weekly"
ENV_FILE="${DOKK_ENV_FILE:-/etc/dokk/dokk.env}"
KEEP_DAILY="${DOKK_KEEP_DAILY:-14}"
KEEP_WEEKLY="${DOKK_KEEP_WEEKLY:-4}"

die() { echo "dokk-backup: ERROR: $*" >&2; exit 1; }

if [ ! -r "$ENV_FILE" ]; then
  die "$ENV_FILE not readable"
fi
url="$(sed -n 's/^DOKK_DATABASE_URL=//p' "$ENV_FILE" | head -n1)"
[ -n "$url" ] || die "no DOKK_DATABASE_URL in $ENV_FILE"
command -v pg_dump >/dev/null 2>&1 || die "pg_dump not on PATH"
command -v pg_restore >/dev/null 2>&1 || die "pg_restore not on PATH"

umask 077
install -d -m 0750 "$DAILY" "$WEEKLY"

stamp="$(date -u +%Y%m%dT%H%M%SZ)"
archive="$DAILY/dokk-$stamp.dump"

# PGDATABASE (a URI) keeps the password out of process argv.
PGDATABASE="$url" pg_dump --format=custom --no-owner --no-privileges --file="$archive.partial"
pg_restore --list "$archive.partial" >/dev/null
mv "$archive.partial" "$archive"

# Keep the newest $2 files matching $3 in directory $1 (GNU find required).
prune_keep() {
  local dir="$1" keep="$2" glob="$3"
  find "$dir" -maxdepth 1 -type f -name "$glob" -printf '%T@ %p\n' \
    | sort -rn | tail -n "+$((keep + 1))" | cut -d' ' -f2- \
    | while IFS= read -r f; do
        [ -n "$f" ] && rm -f "$f"
      done
}

prune_keep "$DAILY" "$KEEP_DAILY" 'dokk-*.dump'

# Sunday (ISO weekday 7) → promote the newest daily dump to a weekly copy.
if [ "$(date +%u)" = "7" ]; then
  week="$(date -u +%Y-W%V)"
  cp -p "$archive" "$WEEKLY/dokk-$week.dump"
  prune_keep "$WEEKLY" "$KEEP_WEEKLY" 'dokk-*.dump'
fi

echo "dokk-backup: $archive"
