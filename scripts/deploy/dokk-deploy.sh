#!/usr/bin/env bash
# Dokk server deploy helper (root-only). Installed by
# scripts/provision-linux-host.sh to /usr/local/sbin/dokk-deploy (0755 root:root).
#
# Validates an incoming server artifact + SHA256, takes a pre-deploy pg_dump
# backup, stages the release under /opt/dokk/releases/<id>, atomically swaps the
# /opt/dokk/current symlink, restarts dokk-server, polls /health, and rolls back
# to the previous release on failure. Prunes old releases (keep 5).
#
# Usage:
#   dokk-deploy <artifact.tar.gz|binary> <sha256> [--version <id>] [--dry-run]
#
#   artifact   tarball (contains a top-level `dokk-server` binary, as produced
#              by scripts/release/linux.sh) or a raw dokk-server binary.
#   sha256     expected SHA-256 hex of the artifact (any case).
#   --version  release id used for /opt/dokk/releases/<id>. Defaults to the
#              first 16 hex chars of the artifact SHA-256. The release workflow
#              passes the git SHA for traceability.
#   --dry-run  verify artifact + checksum and print the plan; makes no changes
#              and does not require root.
#
# Secrets: the database URL is read from the 0600 /etc/dokk/dokk.env file and
# passed to pg_dump via the PGDATABASE environment variable, never on argv, and
# is never printed. Nothing here logs secret values (R9).
#
# Requires GNU coreutils (mv -T, find -printf) and GNU find — the target host is
# Ubuntu 26.04.
set -euo pipefail

RELEASES_ROOT="${DOKK_RELEASES_ROOT:-/opt/dokk/releases}"
CURRENT="${DOKK_CURRENT:-/opt/dokk/current}"
SERVICE="${DOKK_SERVICE:-dokk-server}"
HEALTH_URL="${DOKK_HEALTH_URL:-http://127.0.0.1:18080/health}"
LOG_DIR="${DOKK_LOG_DIR:-/var/log/dokk}"
LOG="$LOG_DIR/deploy.log"
ENV_FILE="${DOKK_ENV_FILE:-/etc/dokk/dokk.env}"
BACKUP_DIR="${DOKK_BACKUP_DIR:-/var/backups/dokk}"
KEEP="${DOKK_KEEP_RELEASES:-5}"
HEALTH_TRIES="${DOKK_HEALTH_TRIES:-30}"
HEALTH_INTERVAL="${DOKK_HEALTH_INTERVAL:-2}"

usage() {
  cat >&2 <<'EOF'
Usage: dokk-deploy <artifact.tar.gz|binary> <sha256> [--version <id>] [--dry-run]
Options:
  --version <id>   release id for /opt/dokk/releases/<id> (default: sha256 prefix)
  --dry-run        verify artifact + checksum and print the plan; no changes, no root
  -h, --help       this message
EOF
}

log() {
  local msg
  msg="$(date -u '+%Y-%m-%dT%H:%M:%SZ') $*"
  if [ -d "$LOG_DIR" ]; then
    printf '%s\n' "$msg" >>"$LOG" 2>/dev/null || true
  fi
  printf '%s\n' "$msg" >&2
}

die() {
  log "ERROR: $*"
  exit 1
}

sha256_file() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | awk '{print $1}'
  else
    die "no sha256sum or shasum tool available"
  fi
}

backup_db() {
  local url archive
  if [ ! -r "$ENV_FILE" ]; then
    log "WARN: $ENV_FILE not readable — skipping pre-deploy backup"
    return 0
  fi
  url="$(sed -n 's/^DOKK_DATABASE_URL=//p' "$ENV_FILE" | head -n1)"
  if [ -z "$url" ]; then
    log "WARN: no DOKK_DATABASE_URL in $ENV_FILE — skipping pre-deploy backup"
    return 0
  fi
  if ! command -v pg_dump >/dev/null 2>&1; then
    die "pg_dump is required for the pre-deploy backup but is not on PATH"
  fi
  # Split postgres://user:pass@host:port/db so the password stays in PGPASSWORD
  # (PGDATABASE does not accept a URI: pg_dump would fall back to the OS user).
  local rest="${url#*://}" user pass hostport host port db
  user="${rest%%:*}"
  rest="${rest#*:}"
  pass="${rest%%@*}"
  rest="${rest#*@}"
  hostport="${rest%%/*}"
  db="${rest#*/}"
  db="${db%%\?*}"
  host="${hostport%%:*}"
  port="${hostport##*:}"
  if [ "$port" = "$hostport" ]; then port=5432; fi
  if [ -z "$user" ] || [ -z "$pass" ] || [ -z "$host" ] || [ -z "$db" ]; then
    die "DOKK_DATABASE_URL in $ENV_FILE is not a postgres://user:pass@host:port/db URL"
  fi
  install -d -m 0750 "$BACKUP_DIR"
  archive="$BACKUP_DIR/pre-deploy-$(date -u +%Y%m%dT%H%M%SZ).dump"
  umask 077
  PGPASSWORD="$pass" pg_dump -h "$host" -p "$port" -U "$user" -d "$db" \
    --format=custom --no-owner --no-privileges --file="$archive.partial"
  if command -v pg_restore >/dev/null 2>&1; then
    PGPASSWORD="$pass" pg_restore --list "$archive.partial" >/dev/null
  fi
  mv "$archive.partial" "$archive"
  log "backup: $archive"
}

stage_release() {
  local release_dir="$1" artifact="$2"
  install -d -m 0755 "$release_dir"
  case "$artifact" in
    *.tar.gz|*.tgz)
      tar -xzf "$artifact" -C "$release_dir" dokk-server
      ;;
    *)
      install -m 0755 "$artifact" "$release_dir/dokk-server"
      ;;
  esac
  if [ ! -f "$release_dir/dokk-server" ]; then
    die "no dokk-server binary staged in $release_dir"
  fi
  chmod 0755 "$release_dir/dokk-server"
}

rollback() {
  local prev="$1"
  log "rollback: restoring previous release"
  rm -f "${CURRENT}.new"
  if [ -n "$prev" ] && [ -d "$prev" ]; then
    ln -s "$prev" "${CURRENT}.new"
    mv -Tf "${CURRENT}.new" "$CURRENT"
  else
    rm -f "$CURRENT"
  fi
  if ! systemctl restart "$SERVICE"; then
    log "rollback: WARN — restart failed after restoring previous release"
  fi
}

health_probe() {
  local i
  for (( i = 0; i < HEALTH_TRIES; i++ )); do
    if grep -q '"status":"ok"' < <(curl -fsS "$HEALTH_URL" 2>/dev/null); then
      return 0
    fi
    sleep "$HEALTH_INTERVAL"
  done
  return 1
}

prune_releases() {
  local current_target="" count=0 dir
  if [ -L "$CURRENT" ]; then
    current_target="$(readlink -f "$CURRENT" 2>/dev/null || true)"
  fi
  while IFS= read -r dir; do
    [ -n "$dir" ] || continue
    count=$((count + 1))
    if [ "$count" -le "$KEEP" ] || [ "$dir" = "$current_target" ]; then
      continue
    fi
    log "prune: removing old release $dir"
    rm -rf "$dir"
  done < <(find "$RELEASES_ROOT" -mindepth 1 -maxdepth 1 -type d -printf '%T@ %p\n' \
    | sort -rn | cut -d' ' -f2-)
}

main() {
  local artifact="" expected="" version="" dry_run=0
  while [ $# -gt 0 ]; do
    case "$1" in
      --dry-run)
        dry_run=1
        ;;
      --version)
        [ $# -ge 2 ] || die "--version requires a value"
        version="$2"
        shift
        ;;
      -h|--help)
        usage
        exit 0
        ;;
      --*)
        die "unknown option: $1"
        ;;
      *)
        if [ -z "$artifact" ]; then
          artifact="$1"
        elif [ -z "$expected" ]; then
          expected="$1"
        else
          die "unexpected argument: $1"
        fi
        ;;
    esac
    shift
  done

  [ -n "$artifact" ] || { usage; die "missing artifact path"; }
  [ -n "$expected" ] || { usage; die "missing sha256"; }
  [ -f "$artifact" ] || die "artifact not found: $artifact"

  local actual
  actual="$(sha256_file "$artifact" | tr 'A-F' 'a-f')"
  expected="$(printf '%s' "$expected" | tr 'A-F' 'a-f')"
  if [ "$actual" != "$expected" ]; then
    die "sha256 mismatch: expected $expected, got $actual"
  fi
  version="${version:-${expected:0:16}}"
  [ -n "$version" ] || die "empty release id"

  local release_dir="$RELEASES_ROOT/$version"

  if [ "$dry_run" -eq 1 ]; then
    echo "dokk-deploy: DRY-RUN (no changes made)"
    echo "  artifact:      $artifact"
    echo "  sha256:        $actual (verified)"
    echo "  release id:    $version"
    echo "  release dir:   $release_dir"
    echo "  current:       $CURRENT"
    echo "  service:       $SERVICE"
    echo "  health probe:  $HEALTH_URL"
    echo "  backup dir:    $BACKUP_DIR"
    echo "  log:           $LOG"
    echo "  actions: verify -> pre-deploy pg_dump -> stage -> atomic symlink swap"
    echo "           -> systemctl restart $SERVICE -> health probe (rollback on"
    echo "           failure) -> prune to keep $KEEP releases"
    exit 0
  fi

  if [ "$(id -u)" -ne 0 ]; then
    die "must run as root (use sudo); --dry-run is available for non-root"
  fi

  log "deploy: starting release $version (artifact $artifact, sha256 $actual)"

  if [ -L "$CURRENT" ] && [ "$(readlink -f "$CURRENT")" = "$release_dir" ]; then
    die "release $version is already current; nothing to do"
  fi

  install -d -m 0755 "$RELEASES_ROOT" "$LOG_DIR"

  backup_db
  stage_release "$release_dir" "$artifact"

  local prev=""
  if [ -L "$CURRENT" ]; then
    prev="$(readlink -f "$CURRENT" 2>/dev/null || true)"
  fi

  rm -f "${CURRENT}.new"
  ln -s "$release_dir" "${CURRENT}.new"
  mv -Tf "${CURRENT}.new" "$CURRENT"

  if ! systemctl restart "$SERVICE"; then
    log "restart failed; rolling back"
    rollback "$prev"
    die "systemctl restart $SERVICE failed"
  fi

  if ! health_probe; then
    log "health probe failed; rolling back"
    rollback "$prev"
    die "health probe against $HEALTH_URL did not return ok"
  fi

  prune_releases
  # Make sure a first deploy survives a reboot (provisioning skips enable when
  # no release exists yet).
  systemctl enable "$SERVICE" >/dev/null 2>&1 || log "WARN: systemctl enable $SERVICE failed"
  log "deploy: released $version successfully"
}

main "$@"
