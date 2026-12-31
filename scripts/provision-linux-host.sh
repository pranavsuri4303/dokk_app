#!/usr/bin/env bash
# One-time Dokk Linux host provisioning (operator-run with sudo TTY on
# rocket-server). Idempotent: safe to re-run. Refuses to print secret values.
#
#   sudo ./scripts/provision-linux-host.sh [--dry-run] [--with-staging] [--apply-tailscale]
#
# Creates service users, directories, Postgres roles/databases (with the vector
# extension), installs the systemd units + deploy helper + sudoers + backup timer
# + logrotate, writes /etc/dokk/dokk.env (0600) via scripts/bootstrap-secrets.sh,
# and documents tailscale-only exposure. Does NOT configure Caddy/cloudflared/DNS.
#
# Requires root unless --dry-run. Target host is Ubuntu 26.04 (GNU coreutils,
# runuser, systemd).
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

RELEASES_ROOT=/opt/dokk/releases
CURRENT=/opt/dokk/current
ENV_FILE=/etc/dokk/dokk.env
HEALTH_URL="${DOKK_HEALTH_URL:-http://127.0.0.1:18080/health}"
TAILSCALE_PORT="${DOKK_TAILSCALE_PORT:-8443}"
TAILSCALE_BACKEND="${DOKK_TAILSCALE_BACKEND:-http://127.0.0.1:18080}"

dry_run=0
with_staging=0
apply_tailscale=0
while [ $# -gt 0 ]; do
  case "$1" in
    --dry-run) dry_run=1 ;;
    --with-staging) with_staging=1 ;;
    --apply-tailscale) apply_tailscale=1 ;;
    -h|--help)
      sed -n '2,13p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *) echo "provision-linux-host: unknown argument: $1" >&2; exit 2 ;;
  esac
  shift
done

info() { echo "provision-linux-host: $*" >&2; }
die() { echo "provision-linux-host: ERROR: $*" >&2; exit 1; }

# url_* globals, filled by parse_url() for the canonical URL bootstrap writes:
# postgres://USER:PASSWORD@HOST:PORT/DB
url_user="" url_pw="" url_db=""
parse_url() {
  local u="$1" rest
  rest="${u#*://}"
  url_user="${rest%%:*}"
  rest="${rest#*:}"
  url_pw="${rest%%@*}"
  rest="${rest#*@}"
  url_db="${rest##*/}"
  url_db="${url_db%%\?*}"
}

ensure_user() {
  local user="$1" shell="$2"
  if id "$user" >/dev/null 2>&1; then
    info "user $user already exists"
    return 0
  fi
  if [ "$dry_run" -eq 1 ]; then
    info "[dry-run] would create user $user (shell=$shell)"
    return 0
  fi
  if [ "$user" = "dokk" ]; then
    useradd --system --no-create-home --shell "$shell" "$user"
  else
    useradd --create-home --shell "$shell" "$user"
  fi
  info "created user $user"
}

ensure_dir() {
  local dir="$1" mode="$2" owner="$3"
  if [ -d "$dir" ]; then
    chmod "$mode" "$dir"
    chown "$owner" "$dir"
    return 0
  fi
  if [ "$dry_run" -eq 1 ]; then
    info "[dry-run] would create $dir ($mode $owner)"
    return 0
  fi
  install -d -m "$mode" -o "${owner%%:*}" -g "${owner#*:}" "$dir"
  info "created $dir ($mode $owner)"
}

install_file() {
  local src="$1" dst="$2" mode="$3" owner="$4"
  if [ "$dry_run" -eq 1 ]; then
    info "[dry-run] would install $src -> $dst ($mode $owner)"
    return 0
  fi
  install -m "$mode" -o "${owner%%:*}" -g "${owner#*:}" "$src" "$dst"
  info "installed $dst ($mode $owner)"
}

run_psql_admin() {
  if ! command -v runuser >/dev/null 2>&1; then
    die "runuser not found — cannot run psql as the postgres user"
  fi
  runuser -u postgres -- psql --set ON_ERROR_STOP=1 --quiet "$@"
}

create_role_db() {
  local user="$1" pw="$2" db="$3"
  if [ "$dry_run" -eq 1 ]; then
    info "[dry-run] would create role=$user db=$db (vector extension pre-created)"
    return 0
  fi
  run_psql_admin --dbname postgres <<SQL
SELECT format('CREATE ROLE %I LOGIN PASSWORD %L', '$user', '$pw')
WHERE NOT EXISTS (SELECT FROM pg_roles WHERE rolname = '$user')
\gexec
SELECT format('ALTER ROLE %I WITH LOGIN PASSWORD %L', '$user', '$pw')
WHERE EXISTS (SELECT FROM pg_roles WHERE rolname = '$user')
\gexec
SELECT format('CREATE DATABASE %I OWNER %I', '$db', '$user')
WHERE NOT EXISTS (SELECT FROM pg_database WHERE datname = '$db')
\gexec
SQL
  run_psql_admin --dbname "$db" <<'SQL'
CREATE EXTENSION IF NOT EXISTS vector;
SQL
  info "provisioned role=$user db=$db (+vector)"
}

provision_db() {
  local url="$1"
  parse_url "$url"
  create_role_db "$url_user" "$url_pw" "$url_db"
}

health_probe() {
  local i
  for (( i = 0; i < 30; i++ )); do
    if grep -q '"status":"ok"' < <(curl -fsS "$HEALTH_URL" 2>/dev/null); then
      return 0
    fi
    sleep 2
  done
  return 1
}

# ── main ──────────────────────────────────────────────────────────────────────

if [ "$dry_run" -eq 0 ] && [ "$(id -u)" -ne 0 ]; then
  die "must run as root (use sudo), or use --dry-run"
fi

info "dry-run: ${dry_run:-0}; staging: ${with_staging:-0}; tailscale apply: ${apply_tailscale:-0}"

# 1. Users
ensure_user dokk /usr/sbin/nologin
ensure_user dokk-deploy /bin/bash
ensure_user dokk-ci /bin/bash

# 2. Directories
ensure_dir /opt/dokk 0755 root:root
ensure_dir "$RELEASES_ROOT" 0755 root:root
ensure_dir /srv/dokk/web/releases 0755 root:root
# /etc/dokk is traverse-only for others (0711 root:root): the DynamicUser
# dokk-server process must stat DOKK_ENV_FILE (0600), while the CI runner's
# ci.env stays 0640 root:gha-dokk. Never 0700 — the server refuses to start
# when the env file path is not accessible.
if [ -d /etc/dokk ]; then
  info "/etc/dokk exists — normalizing to root:root 0711 (files keep their own modes)"
  if [ "$dry_run" -eq 0 ]; then
    chown root:root /etc/dokk
    chmod 0711 /etc/dokk
  fi
else
  ensure_dir /etc/dokk 0711 root:root
fi
ensure_dir /var/backups/dokk 0750 root:root
ensure_dir /var/log/dokk 0755 root:root
ensure_dir /var/lib/dokk/incoming 0750 dokk-deploy:dokk

# 3. Secrets + env file (0600) via bootstrap-secrets.sh
if [ "$dry_run" -eq 1 ]; then
  info "[dry-run] would run scripts/bootstrap-secrets.sh to write $ENV_FILE (0600 root:root)"
else
  if [ ! -x "$REPO_ROOT/scripts/bootstrap-secrets.sh" ]; then
    die "missing $REPO_ROOT/scripts/bootstrap-secrets.sh"
  fi
  if [ "$with_staging" -eq 1 ]; then
    "$REPO_ROOT/scripts/bootstrap-secrets.sh" --with-staging
  else
    "$REPO_ROOT/scripts/bootstrap-secrets.sh"
  fi
fi

# 4. Postgres roles/databases (reads the DB URL bootstrap just wrote)
if [ "$dry_run" -eq 1 ]; then
  info "[dry-run] would create Postgres role/db 'dokk' (+vector)"
  if [ "$with_staging" -eq 1 ]; then
    info "[dry-run] would create Postgres role/db 'dokk_staging' (+vector)"
  fi
else
  [ -r "$ENV_FILE" ] || die "$ENV_FILE not readable after bootstrap"
  db_url="$(sed -n 's/^DOKK_DATABASE_URL=//p' "$ENV_FILE" | head -n1)"
  [ -n "$db_url" ] || die "no DOKK_DATABASE_URL in $ENV_FILE"
  provision_db "$db_url"
  if [ "$with_staging" -eq 1 ]; then
    staging_url="$(sed -n 's/^DOKK_STAGING_DATABASE_URL=//p' "$ENV_FILE" | head -n1)"
    if [ -n "$staging_url" ]; then
      provision_db "$staging_url"
    else
      info "WARN: --with-staging but no DOKK_STAGING_DATABASE_URL in $ENV_FILE"
    fi
  fi
fi

# 5. systemd units + helper + backup script
install_file "$REPO_ROOT/deploy/dokk-server.service" /etc/systemd/system/dokk-server.service 0644 root:root
install_file "$REPO_ROOT/deploy/dokk-backup.service" /etc/systemd/system/dokk-backup.service 0644 root:root
install_file "$REPO_ROOT/deploy/dokk-backup.timer" /etc/systemd/system/dokk-backup.timer 0644 root:root
install_file "$REPO_ROOT/scripts/deploy/dokk-deploy.sh" /usr/local/sbin/dokk-deploy 0755 root:root
install_file "$REPO_ROOT/scripts/deploy/dokk-deploy-web.sh" /usr/local/sbin/dokk-deploy-web 0755 root:root
install_file "$REPO_ROOT/deploy/dokk-backup.sh" /usr/local/sbin/dokk-backup 0755 root:root

# 6. sudoers entry limited to the deploy helpers
if [ "$dry_run" -eq 1 ]; then
  info "[dry-run] would write /etc/sudoers.d/dokk-deploy (0440) and validate with visudo -cf"
else
  install -d -m 0750 /etc/sudoers.d
  umask 022
  cat > /etc/sudoers.d/dokk-deploy <<'EOF'
# Dokk: allow dokk-deploy to run the root deploy helpers only (no shell).
dokk-deploy ALL=(root) NOPASSWD: /usr/local/sbin/dokk-deploy, /usr/local/sbin/dokk-deploy-web
EOF
  chmod 0440 /etc/sudoers.d/dokk-deploy
  visudo -cf /etc/sudoers.d/dokk-deploy
  info "validated /etc/sudoers.d/dokk-deploy"
fi

# 7. logrotate
if [ "$dry_run" -eq 1 ]; then
  info "[dry-run] would write /etc/logrotate.d/dokk"
else
  cat > /etc/logrotate.d/dokk <<'EOF'
/var/log/dokk/deploy.log {
    weekly
    rotate 12
    compress
    missingok
    notifempty
    create 0640 root root
}
EOF
  chmod 0644 /etc/logrotate.d/dokk
  info "wrote /etc/logrotate.d/dokk"
fi

# 8. Backward-compat /usr/local/bin/dokk-server symlink
if [ "$dry_run" -eq 1 ]; then
  info "[dry-run] would symlink /usr/local/bin/dokk-server -> $CURRENT/dokk-server"
else
  ln -sfn "$CURRENT/dokk-server" /usr/local/bin/dokk-server
  info "symlinked /usr/local/bin/dokk-server -> $CURRENT/dokk-server"
fi

# 9. daemon-reload + verify + enable
if [ "$dry_run" -eq 1 ]; then
  info "[dry-run] would run: systemctl daemon-reload; systemd-analyze verify; enable timer; start dokk-server"
else
  systemctl daemon-reload
  systemd-analyze verify /etc/systemd/system/dokk-server.service /etc/systemd/system/dokk-backup.service || \
    info "WARN: systemd-analyze verify reported issues (see above)"
  systemctl enable --now dokk-backup.timer
  info "enabled dokk-backup.timer"
  if [ -e "$CURRENT/dokk-server" ]; then
    systemctl enable --now dokk-server
    if health_probe; then
      info "dokk-server healthy at $HEALTH_URL"
    else
      info "WARN: dokk-server started but /health did not return ok"
    fi
  else
    info "no release at $CURRENT/dokk-server yet — deploy one, then: systemctl enable --now dokk-server"
  fi
fi

# 10. tailscale-only exposure
if [ "$apply_tailscale" -eq 1 ] && [ "$dry_run" -eq 0 ]; then
  if command -v tailscale >/dev/null 2>&1 && tailscale status >/dev/null 2>&1; then
    tailscale serve --bg "--https=$TAILSCALE_PORT" "$TAILSCALE_BACKEND"
    info "tailscale serve: :$TAILSCALE_PORT -> $TAILSCALE_BACKEND"
  else
    info "WARN: tailscale not available/up — run the command below manually"
  fi
fi

cat >&2 <<EOF
provision-linux-host: done.
Tailnet exposure (run once, then verify with: tailscale serve status):
  sudo tailscale serve --bg --https=$TAILSCALE_PORT $TAILSCALE_BACKEND
  # app login default: https://<host>.<tailnet>.ts.net:$TAILSCALE_PORT
See deploy/tailscale-serve.md for details. Secrets were not printed (R9).
EOF
