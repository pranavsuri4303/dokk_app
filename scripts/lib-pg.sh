#!/usr/bin/env bash
# Sourced by db-backup.sh / db-restore.sh / restore-drill.sh.
# pg_run <tool> <postgres-url> [args...] runs a Postgres client tool against the
# URL: the host binary when installed (production, CI), else the dev container's
# (Docker Desktop hosts have no client; the container reaches itself on its own socket).

pg_run() {
  local tool="$1" url="$2"
  shift 2
  if command -v "$tool" >/dev/null 2>&1; then
    "$tool" --dbname "$url" "$@"
    return
  fi
  local re='^postgres(ql)?://([^:@/]+)(:([^@/]*))?@(localhost|127\.0\.0\.1)(:[0-9]+)?/([^?]+)'
  if ! command -v docker >/dev/null 2>&1 || ! [[ "$url" =~ $re ]]; then
    echo "lib-pg: $tool not on PATH and the URL is not the local dev container" >&2
    return 1
  fi
  docker exec -i -e "PGPASSWORD=${BASH_REMATCH[4]}" "${DOKK_PG_CONTAINER:-dokk-dev-pg}" \
    "$tool" -U "${BASH_REMATCH[2]}" -d "${BASH_REMATCH[7]}" "$@"
}

# pg_url_with_db <postgres-url> <database> — same server and credentials, other database.
pg_url_with_db() {
  local base="${1%%\?*}"      # server + path before any ?query
  local query="${1#"$base"}"  # "" or "?query"
  printf '%s/%s%s\n' "${base%/*}" "$2" "$query"
}

# pg_archive_ok <archive> — true when pg_restore can read the archive's table of contents.
pg_archive_ok() {
  if command -v pg_restore >/dev/null 2>&1; then
    pg_restore --list "$1" >/dev/null
  else
    docker exec -i "${DOKK_PG_CONTAINER:-dokk-dev-pg}" pg_restore --list <"$1" >/dev/null
  fi
}
