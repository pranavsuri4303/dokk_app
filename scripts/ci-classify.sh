#!/usr/bin/env bash
# Classify a GitHub event's changed paths into CI job flags. Fail closed.
# Usage:
#   ./scripts/ci-classify.sh              # print key=value lines for GITHUB_OUTPUT
#   ./scripts/ci-classify.sh --self-test  # deterministic unit checks
set -euo pipefail

all_true() {
  docs_only=false
  workspace=true
  wasm=true
  citations=true
  server=true
  web=true
  deny=true
  apple=true
}

all_false() {
  docs_only=false
  workspace=false
  wasm=false
  citations=false
  server=false
  web=false
  deny=false
  apple=false
}

emit() {
  printf 'docs_only=%s\n' "$docs_only"
  printf 'workspace=%s\n' "$workspace"
  printf 'wasm=%s\n' "$wasm"
  printf 'citations=%s\n' "$citations"
  printf 'server=%s\n' "$server"
  printf 'web=%s\n' "$web"
  printf 'deny=%s\n' "$deny"
  printf 'apple=%s\n' "$apple"
}

classify_files() {
  local files="$1"
  local saw=false
  local only_docs=true
  all_false

  if [[ -z "$files" ]]; then
    all_true
    return
  fi

  while IFS= read -r path; do
    [[ -z "$path" ]] && continue
    saw=true
    case "$path" in
      docs/api/* | docs/api | scripts/check-citations.py | scripts/gen-contract.py | vendor | vendor/*)
        citations=true
        workspace=true
        only_docs=false
        ;;
      *.md | *.MD)
        ;;
      crates/dokk-server/* | crates/dokk-server | docker-compose*.yml | scripts/ci-pg-reset.sh | scripts/server-smoke.sh | scripts/restore-drill.sh | scripts/db-backup.sh | scripts/db-restore.sh | scripts/lib-pg.sh | scripts/check-schema-snapshot.py | scripts/check-migration-safety.py)
        server=true
        workspace=true
        deny=true
        only_docs=false
        ;;
      crates/dokk-client/* | crates/dokk-client | crates/dokk-domain/* | crates/dokk-domain)
        wasm=true
        workspace=true
        deny=true
        only_docs=false
        ;;
      crates/* | Cargo.toml | Cargo.lock | rust-toolchain.toml | deny.toml | clippy.toml)
        workspace=true
        deny=true
        only_docs=false
        ;;
      web/* | web)
        web=true
        only_docs=false
        ;;
      design/* | design)
        web=true
        workspace=true
        only_docs=false
        ;;
      apple/* | apple | .swift-format)
        apple=true
        only_docs=false
        ;;
      .github/* | Makefile | scripts/* | scripts)
        all_true
        return
        ;;
      *)
        all_true
        return
        ;;
    esac
  done <<< "$files"

  if [[ "$saw" != true ]]; then
    all_true
    return
  fi
  docs_only=$only_docs
}

collect_files() {
  files=""
  if [[ "${CI_CLASSIFY_FORCE_ALL:-}" == "true" ]]; then
    return
  fi
  if [[ "${GITHUB_EVENT_NAME:-}" == "workflow_dispatch" || "${GITHUB_EVENT_NAME:-}" == "workflow_call" ]]; then
    return
  fi
  if [[ "${GITHUB_EVENT_NAME:-}" == "pull_request" ]]; then
    : "${GITHUB_BASE_REF:?}"
    git fetch --no-tags origin "${GITHUB_BASE_REF}"
    files="$(git diff --name-only "origin/${GITHUB_BASE_REF}...HEAD")"
  elif [[ "${GITHUB_EVENT_NAME:-}" == "push" ]]; then
    before="${GITHUB_EVENT_BEFORE:-}"
    sha="${GITHUB_SHA:-HEAD}"
    if [[ -n "$before" && ! "$before" =~ ^0+$ ]]; then
      if ! git cat-file -e "${before}^{commit}" 2>/dev/null; then
        git fetch --no-tags origin "$before" || true
      fi
      if git cat-file -e "${before}^{commit}" 2>/dev/null; then
        files="$(git diff --name-only "$before" "$sha")"
      fi
    fi
  fi
}

expect_flag() {
  local output="$1" key="$2" want="$3"
  local got
  got="$(printf '%s\n' "$output" | awk -F= -v k="$key" '$1 == k { print $2 }')"
  if [[ "$got" != "$want" ]]; then
    echo "ci-classify self-test: $key want $want got $got" >&2
    echo "$output" >&2
    exit 1
  fi
}

self_test() {
  local out
  out="$(classify_files $'README.md\ndocs/foo.md'; emit)"
  expect_flag "$out" docs_only true
  expect_flag "$out" workspace false
  expect_flag "$out" web false

  out="$(classify_files $'web/src/routes/+page.svelte'; emit)"
  expect_flag "$out" docs_only false
  expect_flag "$out" web true
  expect_flag "$out" workspace false
  expect_flag "$out" server false
  expect_flag "$out" apple false

  out="$(classify_files $'apple/Shared/DokkBridge.swift'; emit)"
  expect_flag "$out" apple true
  expect_flag "$out" workspace false
  expect_flag "$out" web false

  out="$(classify_files $'crates/dokk-server/src/auth/account.rs'; emit)"
  expect_flag "$out" server true
  expect_flag "$out" workspace true
  expect_flag "$out" wasm false

  out="$(classify_files $'crates/dokk-client/src/lib.rs'; emit)"
  expect_flag "$out" wasm true
  expect_flag "$out" workspace true
  expect_flag "$out" server false

  out="$(classify_files $'.github/workflows/ci.yml'; emit)"
  expect_flag "$out" workspace true
  expect_flag "$out" server true
  expect_flag "$out" web true

  out="$(classify_files ''; emit)"
  expect_flag "$out" workspace true
  expect_flag "$out" docs_only false

  out="$(GITHUB_EVENT_NAME=pull_request CI_CLASSIFY_FORCE_ALL='' "$0")"
  expect_flag "$out" workspace true
  expect_flag "$out" server true
  expect_flag "$out" web true

  echo "ci-classify: self-test ok"
}

if [[ "${1:-}" == "--self-test" ]]; then
  self_test
  exit 0
fi

if [[ "${CI_CLASSIFY_FORCE_ALL:-}" == "true" || "${GITHUB_EVENT_NAME:-}" == "workflow_dispatch" || "${GITHUB_EVENT_NAME:-}" == "workflow_call" || "${GITHUB_EVENT_NAME:-}" == "pull_request" ]]; then
  all_true
  emit
  exit 0
fi

collect_files
classify_files "$files"
emit
