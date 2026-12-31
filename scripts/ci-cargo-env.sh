#!/usr/bin/env bash
# Point Cargo at the warm host cache when this run is the only user of that
# cache. Overlapping workflow runs get a private directory so they do not wait
# on one Cargo lock. git clean does not delete the host cache. Usage:
#   ci-cargo-env.sh dev|wasm|release
#   ci-cargo-env.sh --promote dev|wasm|release
#   ci-cargo-env.sh --release-active
#   ci-cargo-env.sh --self-test
set -euo pipefail

root="${DOKK_CI_CACHE_ROOT:-/srv/gha-dokk/ci-cache}"
active_ttl_min="${DOKK_CI_ACTIVE_TTL_MIN:-180}"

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

run_choice() {
  printf '%s/runs/%s/choice-%s\n' "$root" "$GITHUB_RUN_ID" "$1"
}

record_choice() {
  local kind="$1"
  local choice="$2"
  mkdir -p "$root/runs/$GITHUB_RUN_ID"
  printf '%s\n' "$choice" > "$(run_choice "$kind")"
}

active_dir() {
  printf '%s/active/%s\n' "$root" "$1"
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

drop_stale_active() {
  local kind="$1"
  local dir
  dir="$(active_dir "$kind")"
  mkdir -p "$dir"
  find "$dir" -mindepth 1 -maxdepth 1 -type f -mmin +"$active_ttl_min" -delete
}

other_run_active() {
  local kind="$1"
  local dir stamp
  dir="$(active_dir "$kind")"
  [[ -d "$dir" ]] || return 1
  for stamp in "$dir"/*; do
    [[ -e "$stamp" ]] || continue
    if [[ "$(basename "$stamp")" != "$GITHUB_RUN_ID" ]]; then
      return 0
    fi
  done
  return 1
}

touch_active() {
  local kind="$1"
  mkdir -p "$(active_dir "$kind")"
  touch "$(active_dir "$kind")/$GITHUB_RUN_ID"
}

seed_run_dir() {
  local kind="$1"
  local shared target
  shared="$(shared_dir "$kind")"
  target="$(run_dir "$kind")"
  rm -rf "$target"
  mkdir -p "$target"
  if [[ -d "$shared" ]]; then
    cp -a "$shared"/. "$target"/
  fi
  record_choice "$kind" private
}

copy_tree() {
  local src="$1"
  local dst="$2"
  local staging="$3"
  rm -rf "$staging"
  mkdir -p "$staging"
  cp -a "$src"/. "$staging"/
  rm -rf "$dst"
  mv "$staging" "$dst"
}

promote_run_dir() {
  local kind="$1"
  local shared target lock staging
  if [[ -z "${GITHUB_RUN_ID:-}" ]] || ! host_cache_ready; then
    return 0
  fi
  shared="$(shared_dir "$kind")"
  target="$(run_dir "$kind")"
  [[ -f "$(run_choice "$kind")" ]] || return 0
  [[ "$(cat "$(run_choice "$kind")")" == private ]] || return 0
  [[ -d "$target" ]] || return 0
  lock="$(lock_file "$kind")"
  staging="$root/target-$kind.promote.$$"
  (
    flock 9
    drop_stale_active "$kind"
    touch_active "$kind"
    if other_run_active "$kind"; then
      exit 0
    fi
    copy_tree "$target" "$shared" "$staging"
  ) 9>"$lock"
}

select_target() {
  local kind="$1"
  local target lock choice
  if host_cache_ready; then
    cleanup_old_runs
    if [[ -n "${GITHUB_RUN_ID:-}" ]]; then
      lock="$(lock_file "$kind")"
      choice="$(mktemp)"
      (
        flock 9
        drop_stale_active "$kind"
        touch_active "$kind"
        if [[ -f "$(run_choice "$kind")" ]]; then
          if [[ "$(cat "$(run_choice "$kind")")" == private ]]; then
            printf '%s\n' "$(run_dir "$kind")"
          else
            mkdir -p "$(shared_dir "$kind")"
            printf '%s\n' "$(shared_dir "$kind")"
          fi
        elif other_run_active "$kind"; then
          seed_run_dir "$kind"
          printf '%s\n' "$(run_dir "$kind")"
        else
          mkdir -p "$(shared_dir "$kind")"
          record_choice "$kind" shared
          printf '%s\n' "$(shared_dir "$kind")"
        fi
      ) 9>"$lock" >"$choice"
      target="$(cat "$choice")"
      rm -f "$choice"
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

release_active() {
  local kind
  if [[ -z "${GITHUB_RUN_ID:-}" ]] || ! host_cache_ready; then
    return 0
  fi
  for kind in dev wasm release; do
    rm -f "$(active_dir "$kind")/$GITHUB_RUN_ID"
  done
}

self_test() {
  local tmp env_file a b c
  tmp="$(mktemp -d)"
  env_file="$tmp/github.env"
  mkdir -p "$tmp/cache/target-dev"
  echo seeded > "$tmp/cache/target-dev/marker"

  DOKK_CI_CACHE_ROOT="$tmp/cache" GITHUB_RUN_ID=111 GITHUB_ENV="$env_file" \
    "$0" dev >/dev/null
  a="$(awk -F= '/^CARGO_TARGET_DIR=/{print $2}' "$env_file")"
  [[ "$a" == "$tmp/cache/target-dev" ]]
  [[ -f "$tmp/cache/active/dev/111" ]]

  : > "$env_file"
  DOKK_CI_CACHE_ROOT="$tmp/cache" GITHUB_RUN_ID=222 GITHUB_ENV="$env_file" \
    "$0" dev >/dev/null
  b="$(awk -F= '/^CARGO_TARGET_DIR=/{print $2}' "$env_file")"
  [[ "$b" == "$tmp/cache/runs/222/target-dev" ]]
  [[ -f "$tmp/cache/runs/222/target-dev/marker" ]]
  [[ "$a" != "$b" ]]

  : > "$env_file"
  DOKK_CI_CACHE_ROOT="$tmp/cache" GITHUB_RUN_ID=111 GITHUB_ENV="$env_file" \
    "$0" dev >/dev/null
  c="$(awk -F= '/^CARGO_TARGET_DIR=/{print $2}' "$env_file")"
  [[ "$c" == "$tmp/cache/target-dev" ]]

  echo isolated > "$tmp/cache/runs/222/target-dev/marker"
  DOKK_CI_CACHE_ROOT="$tmp/cache" GITHUB_RUN_ID=222 "$0" --promote dev
  grep -qx seeded "$tmp/cache/target-dev/marker"

  DOKK_CI_CACHE_ROOT="$tmp/cache" GITHUB_RUN_ID=111 "$0" --release-active
  [[ ! -f "$tmp/cache/active/dev/111" ]]
  DOKK_CI_CACHE_ROOT="$tmp/cache" GITHUB_RUN_ID=222 "$0" --promote dev
  grep -qx isolated "$tmp/cache/target-dev/marker"

  DOKK_CI_CACHE_ROOT="$tmp/cache" GITHUB_RUN_ID=222 "$0" --release-active
  : > "$env_file"
  DOKK_CI_CACHE_ROOT="$tmp/cache" GITHUB_RUN_ID=333 GITHUB_ENV="$env_file" \
    "$0" dev >/dev/null
  a="$(awk -F= '/^CARGO_TARGET_DIR=/{print $2}' "$env_file")"
  [[ "$a" == "$tmp/cache/target-dev" ]]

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

if [[ "${1:-}" == "--release-active" ]]; then
  release_active
  echo "ci-cargo-env: run cache claim released"
  exit 0
fi

check_kind "${1:-dev}"
select_target "${1:-dev}"
