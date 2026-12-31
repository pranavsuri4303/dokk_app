#!/usr/bin/env bash
# Dokk web deploy helper (root-only). Installed by
# scripts/provision-linux-host.sh to /usr/local/sbin/dokk-deploy-web.
#
# Verifies the web tarball checksum, stages /srv/dokk/web/releases/<id>,
# writes dokk-version.json, atomically flips /srv/dokk/web/current, and
# prunes old releases. Does not change Caddy or tailscale serve.
#
# Usage:
#   dokk-deploy-web <dokk-web-VERSION.tar.gz> <sha256> --version <id> --release <vX.Y.Z> [--dry-run]
set -euo pipefail

RELEASES_ROOT="${DOKK_WEB_RELEASES_ROOT:-/srv/dokk/web/releases}"
CURRENT="${DOKK_WEB_CURRENT:-/srv/dokk/web/current}"
LOG_DIR="${DOKK_LOG_DIR:-/var/log/dokk}"
LOG="$LOG_DIR/deploy.log"
KEEP="${DOKK_KEEP_RELEASES:-5}"

usage() {
  cat >&2 <<'EOF'
Usage: dokk-deploy-web <artifact.tar.gz> <sha256> --version <id> --release <vX.Y.Z> [--dry-run]
  --version   release directory id, usually the git SHA
  --release   version tag recorded in dokk-version.json
  --dry-run   verify the artifact and print the plan; no changes, no root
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
  else
    shasum -a 256 "$1" | awk '{print $1}'
  fi
}

artifact=""
expected=""
version=""
release=""
dry_run=0

while [ $# -gt 0 ]; do
  case "$1" in
    --dry-run) dry_run=1 ;;
    --version)
      [ $# -ge 2 ] || die "--version requires a value"
      version="$2"
      shift
      ;;
    --release)
      [ $# -ge 2 ] || die "--release requires a value"
      release="$2"
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    --*) die "unknown option: $1" ;;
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
[ -n "$version" ] || die "missing --version"
[ -n "$release" ] || die "missing --release"
[ -f "$artifact" ] || die "artifact not found: $artifact"
[[ "$version" =~ ^[A-Za-z0-9._-]+$ ]] || die "unsafe release id"
[[ "$release" =~ ^v[0-9]+\.[0-9]+\.[0-9]+([.-][A-Za-z0-9._-]+)?$ ]] || die "unsafe release tag"

actual="$(sha256_file "$artifact" | tr 'A-F' 'a-f')"
expected="$(printf '%s' "$expected" | tr 'A-F' 'a-f')"
[ "$actual" = "$expected" ] || die "sha256 mismatch"

release_dir="$RELEASES_ROOT/$version"
if [ "$dry_run" -eq 1 ]; then
  echo "dokk-deploy-web: DRY-RUN (no changes made)"
  echo "  artifact:    $artifact"
  echo "  sha256:      $actual (verified)"
  echo "  release id:  $version"
  echo "  release tag: $release"
  echo "  release dir: $release_dir"
  echo "  current:     $CURRENT"
  exit 0
fi

[ "$(id -u)" -eq 0 ] || die "must run as root (use sudo); --dry-run is available for non-root"

install -d -m 0755 "$RELEASES_ROOT" "$LOG_DIR"
stage="$(mktemp -d "$RELEASES_ROOT/.stage.XXXXXX")"
tar -xzf "$artifact" -C "$stage"
if [ -f "$stage/build/index.html" ]; then
  src="$stage/build"
elif [ -f "$stage/index.html" ]; then
  src="$stage"
else
  rm -rf "$stage"
  die "web artifact has no index.html"
fi

rm -rf "$release_dir"
install -d -m 0755 "$release_dir"
cp -a "$src"/. "$release_dir"/
rm -rf "$stage"
printf '{"version":"%s","git":"%s"}\n' "$release" "$version" > "$release_dir/dokk-version.json"
chmod 0644 "$release_dir/dokk-version.json"

rm -f "${CURRENT}.new"
ln -s "$release_dir" "${CURRENT}.new"
mv -Tf "${CURRENT}.new" "$CURRENT"

# Keep the newest releases, including the one current points at.
mapfile -t old < <(find "$RELEASES_ROOT" -mindepth 1 -maxdepth 1 -type d ! -name '.stage.*' -printf '%T@ %p\n' | sort -nr | awk -v keep="$KEEP" 'NR>keep {print $2}')
if [ "${#old[@]}" -gt 0 ]; then
  for dir in "${old[@]}"; do
    [ "$(readlink -f "$CURRENT")" = "$dir" ] && continue
    rm -rf "$dir"
  done
fi

log "deploy-web: released $release at $version"
