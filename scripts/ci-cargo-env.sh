#!/usr/bin/env bash
# Point Cargo at a per-run target directory when the self-hosted cache is
# writable. Overlapping workflow runs must not share one Cargo lock. git clean
# does not delete the host cache. Usage:
#   ci-cargo-env.sh dev|wasm|release
#   ci-cargo-env.sh --promote dev|wasm|release
#   ci-cargo-env.sh --self-test
set -euo pipefail

root="${DOKK_CI_CACHE_ROOT:-/srv/gha-dokk/ci-cache}"

usage() {
  echo "ci-cargo-env: kind must be dev, wasm, or release" >&2
  exit 1
}

check_kind() {
  case "$1" in
    dev | wasm | release) ;;
    *) usage ;;
  esac
}

host_cache_ready() {
  mkdir -p "$root" 2>/dev/null && [[ -w "$root" ]]
}

shared_dir() {
  printf '%s/target-%s\n' "$root" "$1"
}

run_dir() {
  printf '%s/runs/%s/target-%s\n' "$root" "$GITHUB_RUN_ID" "$1"
}

lock_file() {
  mkdir -p "$root/locks"
  printf '%s/locks/target-%s.lock\n' "$root" "$1"
}

cleanup_old_runs() {
  local runs="$root/runs"
  [[ -d "$runs" ]] || return 0
  find "$runs" -mindepth 1 -maxdepth 1 -type d -mtime +2 ! -name "${GITHUB_RUN_ID:-}" -exec rm -rf {} +
}

seed_run_dir() {
  local kind="$1"
  local shared target marker lock
  shared="$(shared_dir "$kind")"
  target="$(run_dir "$kind")"
  marker="$target/.dokk-seeded"
  lock="$(lock_file "$kind")"
  mkdir -p "$target"
  if [[ -f "$marker" ]]; then
    return 0
  fi
  (
    flock 9
    if [[ -f "$marker" ]]; then
      exit 0
    fi
    if [[ -d "$shared" ]]; then
      cp -a "$shared"/. "$target"/
    fi
    touch "$marker"
  ) 9>"$lock"
}

promote_run_dir() {
  local kind="$1"
  local shared target lock staging
  if [[ -z "${GITHUB_RUN_ID:-}" ]] || ! host_cache_ready; then
    return 0
  fi
  shared="$(shared_dir "$kind")"
  target="$(run_dir "$kind")"
  [[ -d "$target" ]] || return 0
  lock="$(lock_file "$kind")"
  staging="$root/target-$kind.promote.$$"
  (
    flock 9
    rm -rf "$staging"
    cp -a "$target" "$staging"
    rm -rf "$shared"
    mv "$staging" "$shared"
  ) 9>"$lock"
}

select_target() {
  local kind="$1"
  local target
  if host_cache_ready; then
    cleanup_old_runs
    if [[ -n "${GITHUB_RUN_ID:-}" ]]; then
      seed_run_dir "$kind"
      target="$(run_dir "$kind")"
    else
      mkdir -p "$(shared_dir "$kind")"
      target="$(shared_dir "$kind")"
    fi
  else
    target="${GITHUB_WORKSPACE:-$PWD}/target"
  fi
  if [[ -n "${GITHUB_ENV:-}" ]]; then
    {
      echo "CARGO_TARGET_DIR=$target"
      echo "CARGO_INCREMENTAL=1"
    } >> "$GITHUB_ENV"
  fi
  echo "ci-cargo-env: $kind target ready"
}

self_test() {
  local tmp env_file a b
  tmp="$(mktemp -d)"
  env_file="$tmp/github.env"
  mkdir -p "$tmp/cache/target-dev"
  echo seeded > "$tmp/cache/target-dev/marker"

  DOKK_CI_CACHE_ROOT="$tmp/cache" GITHUB_RUN_ID=111 GITHUB_ENV="$env_file" \
    "$0" dev >/dev/null
  a="$(awk -F= '/^CARGO_TARGET_DIR=/{print $2}' "$env_file")"
  [[ "$a" == "$tmp/cache/runs/111/target-dev" ]]
  [[ -f "$tmp/cache/runs/111/target-dev/marker" ]]

  : > "$env_file"
  DOKK_CI_CACHE_ROOT="$tmp/cache" GITHUB_RUN_ID=222 GITHUB_ENV="$env_file" \
    "$0" dev >/dev/null
  b="$(awk -F= '/^CARGO_TARGET_DIR=/{print $2}' "$env_file")"
  [[ "$b" == "$tmp/cache/runs/222/target-dev" ]]
  [[ "$a" != "$b" ]]

  echo promoted > "$tmp/cache/runs/111/target-dev/marker"
  DOKK_CI_CACHE_ROOT="$tmp/cache" GITHUB_RUN_ID=111 "$0" --promote dev
  grep -qx promoted "$tmp/cache/target-dev/marker"

  if mkdir -p "$tmp/ro" && chmod a-w "$tmp/ro"; then
    : > "$env_file"
    DOKK_CI_CACHE_ROOT="$tmp/ro/cache" GITHUB_WORKSPACE="$tmp/ws" GITHUB_ENV="$env_file" \
      "$0" dev >/dev/null
    grep -qx "CARGO_TARGET_DIR=$tmp/ws/target" "$env_file"
    chmod u+w "$tmp/ro"
  fi

  rm -rf "$tmp"
  echo "ci-cargo-env: self-test ok"
}

if [[ "${1:-}" == "--self-test" ]]; then
  self_test
  exit 0
fi

if [[ "${1:-}" == "--promote" ]]; then
  check_kind "${2:-}"
  promote_run_dir "$2"
  echo "ci-cargo-env: $2 cache promoted"
  exit 0
fi

check_kind "${1:-dev}"
select_target "${1:-dev}"
