#!/usr/bin/env bash
# Point Cargo at the warm host cache when this run is the only user of that
# cache. Overlapping workflow runs get a private directory so they do not wait
# on one Cargo lock. A private copy is skipped when it would fill the runner
# disk; that run waits and then builds in the warm cache. git clean does not
# delete the host cache. Usage:
#   ci-cargo-env.sh dev|wasm|release
#   ci-cargo-env.sh --promote dev|wasm|release
#   ci-cargo-env.sh --release-active
#   ci-cargo-env.sh --self-test
set -euo pipefail

root="${DOKK_CI_CACHE_ROOT:-/srv/gha-dokk/ci-cache}"
active_ttl_min="${DOKK_CI_ACTIVE_TTL_MIN:-180}"
min_free_kb="${DOKK_CI_MIN_FREE_KB:-1048576}"
cache_wait_sec="${DOKK_CI_CACHE_WAIT_SEC:-1800}"
cache_wait_sleep="${DOKK_CI_CACHE_WAIT_SLEEP:-2}"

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

avail_kb() {
  df -Pk "$root" | awk 'NR == 2 { print $4 }'
}

tree_kb() {
  local path="$1"
  if [[ -d "$path" ]]; then
    du -sk "$path" | awk '{ print $1 }'
  else
    printf '0\n'
  fi
}

reflink_supported() {
  local probe
  probe="$(mktemp -d "$root/reflink-probe.XXXXXX")"
  printf 'x\n' > "$probe/src"
  if cp --reflink=always "$probe/src" "$probe/dst" 2>/dev/null; then
    rm -rf "$probe"
    return 0
  fi
  rm -rf "$probe"
  return 1
}

copy_would_fill_disk() {
  local src="$1"
  local avail need
  avail="$(avail_kb)"
  if (( avail <= min_free_kb )); then
    return 0
  fi
  if reflink_supported; then
    return 1
  fi
  need="$(tree_kb "$src")"
  (( avail < need + min_free_kb ))
}

run_is_active() {
  local id="$1"
  local kind
  for kind in dev wasm release; do
    [[ -f "$(active_dir "$kind")/$id" ]] && return 0
  done
  return 1
}

drop_stale_active() {
  local kind="$1"
  local dir
  dir="$(active_dir "$kind")"
  mkdir -p "$dir"
  find "$dir" -mindepth 1 -maxdepth 1 -type f -mmin +"$active_ttl_min" -delete
}

drop_all_stale_active() {
  local kind
  for kind in dev wasm release; do
    drop_stale_active "$kind"
  done
}

cleanup_inactive_runs() {
  local runs="$root/runs"
  local dir id
  [[ -d "$runs" ]] || return 0
  drop_all_stale_active
  for dir in "$runs"/*; do
    [[ -d "$dir" ]] || continue
    id="$(basename "$dir")"
    [[ "$id" == "${GITHUB_RUN_ID:-}" ]] && continue
    if ! run_is_active "$id"; then
      rm -rf "$dir"
    fi
  done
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

drop_own_active() {
  local kind="$1"
  rm -f "$(active_dir "$kind")/$GITHUB_RUN_ID"
}

copy_tree_contents() {
  local src="$1"
  local dst="$2"
  cp -a --reflink=auto "$src"/. "$dst"/
}

seed_run_dir() {
  local kind="$1"
  local shared target
  shared="$(shared_dir "$kind")"
  target="$(run_dir "$kind")"
  rm -rf "$target"
  mkdir -p "$target"
  if [[ -d "$shared" ]]; then
    if ! copy_tree_contents "$shared" "$target"; then
      rm -rf "$target"
      echo "ci-cargo-env: failed to seed private $kind cache" >&2
      exit 1
    fi
  fi
  record_choice "$kind" private
}

copy_tree() {
  local src="$1"
  local dst="$2"
  local staging="$3"
  rm -rf "$staging"
  mkdir -p "$staging"
  copy_tree_contents "$src" "$staging"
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
    if copy_would_fill_disk "$target"; then
      echo "ci-cargo-env: skip $kind promote; copy would fill the runner disk" >&2
      exit 0
    fi
    copy_tree "$target" "$shared" "$staging"
  ) 9>"$lock"
}

choose_target() {
  local kind="$1"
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
    if [[ -d "$(shared_dir "$kind")" ]] && copy_would_fill_disk "$(shared_dir "$kind")"; then
      drop_own_active "$kind"
      printf 'WAIT\n'
    else
      seed_run_dir "$kind"
      printf '%s\n' "$(run_dir "$kind")"
    fi
  else
    mkdir -p "$(shared_dir "$kind")"
    record_choice "$kind" shared
    printf '%s\n' "$(shared_dir "$kind")"
  fi
}

select_target() {
  local kind="$1"
  local target lock choice waited=0
  if host_cache_ready; then
    cleanup_inactive_runs
    if [[ -n "${GITHUB_RUN_ID:-}" ]]; then
      lock="$(lock_file "$kind")"
      choice="$(mktemp)"
      while true; do
        (
          flock 9
          choose_target "$kind"
        ) 9>"$lock" >"$choice"
        target="$(cat "$choice")"
        if [[ "$target" != WAIT ]]; then
          break
        fi
        if (( waited >= cache_wait_sec )); then
          rm -f "$choice"
          echo "ci-cargo-env: timed out waiting for the $kind cache" >&2
          exit 1
        fi
        sleep "$cache_wait_sleep"
        waited=$((waited + cache_wait_sleep))
      done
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
  rm -rf "$root/runs/$GITHUB_RUN_ID"
}

self_test() {
  local tmp env_file a b c avail waiter
  tmp="$(mktemp -d)"
  env_file="$tmp/github.env"
  mkdir -p "$tmp/cache/target-dev"
  echo seeded > "$tmp/cache/target-dev/marker"
  export DOKK_CI_MIN_FREE_KB=0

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
  [[ ! -d "$tmp/cache/runs/222" ]]
  : > "$env_file"
  DOKK_CI_CACHE_ROOT="$tmp/cache" GITHUB_RUN_ID=333 GITHUB_ENV="$env_file" \
    "$0" dev >/dev/null
  a="$(awk -F= '/^CARGO_TARGET_DIR=/{print $2}' "$env_file")"
  [[ "$a" == "$tmp/cache/target-dev" ]]
  DOKK_CI_CACHE_ROOT="$tmp/cache" GITHUB_RUN_ID=333 "$0" --release-active

  mkdir -p "$tmp/cache/runs/999/target-dev"
  echo leftover > "$tmp/cache/runs/999/target-dev/marker"
  : > "$env_file"
  DOKK_CI_CACHE_ROOT="$tmp/cache" GITHUB_RUN_ID=444 GITHUB_ENV="$env_file" \
    "$0" dev >/dev/null
  [[ ! -d "$tmp/cache/runs/999" ]]
  DOKK_CI_CACHE_ROOT="$tmp/cache" GITHUB_RUN_ID=444 "$0" --release-active

  DOKK_CI_CACHE_ROOT="$tmp/cache" GITHUB_RUN_ID=555 GITHUB_ENV="$env_file" \
    "$0" dev >/dev/null
  avail="$(df -Pk "$tmp/cache" | awk 'NR == 2 { print $4 }')"
  : > "$env_file"
  (
    sleep 1
    DOKK_CI_CACHE_ROOT="$tmp/cache" GITHUB_RUN_ID=555 "$0" --release-active
  ) &
  waiter=$!
  DOKK_CI_CACHE_ROOT="$tmp/cache" DOKK_CI_MIN_FREE_KB="$((avail + 1024))" \
    DOKK_CI_CACHE_WAIT_SEC=10 DOKK_CI_CACHE_WAIT_SLEEP=1 \
    GITHUB_RUN_ID=666 GITHUB_ENV="$env_file" \
    "$0" dev >/dev/null
  wait "$waiter"
  a="$(awk -F= '/^CARGO_TARGET_DIR=/{print $2}' "$env_file")"
  [[ "$a" == "$tmp/cache/target-dev" ]]
  [[ ! -d "$tmp/cache/runs/666/target-dev" ]]
  DOKK_CI_CACHE_ROOT="$tmp/cache" GITHUB_RUN_ID=666 "$0" --release-active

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
