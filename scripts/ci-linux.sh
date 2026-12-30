#!/usr/bin/env bash
# Linux gate bundle for the self-hosted runner and host bring-up.
# Swift/Xcode gates (swift-lint, ffi) are local-only on macOS and skipped here.
# Secrets come from the environment, or are fetched from 1Password when
# OP_SERVICE_ACCOUNT_TOKEN is set; see docs/ops-runbook.md.
set -euo pipefail
cd "$(dirname "$0")/.."

need() {
  command -v "$1" >/dev/null 2>&1 || {
    echo "ci-linux: missing $1" >&2
    exit 1
  }
}

need cargo
need python3
need psql
need pg_dump
need jq
need shellcheck
need actionlint

# Fetch secrets from 1Password when the service-account token is present
# (no plaintext env file). Values are read into env only — never printed.
if [[ -z "${DOKK_TEST_DATABASE_URL:-}" && -n "${OP_SERVICE_ACCOUNT_TOKEN:-}" ]]; then
  command -v op >/dev/null 2>&1 || { echo "ci-linux: OP_SERVICE_ACCOUNT_TOKEN set but op CLI missing" >&2; exit 1; }
  DOKK_TEST_DATABASE_URL="$(op read 'op://Dokk/rocket-server-ci-runner/DOKK_TEST_DATABASE_URL')"
  DOKK_SMOKE_DATABASE_URL="$(op read 'op://Dokk/rocket-server-ci-runner/DOKK_SMOKE_DATABASE_URL')"
  DOKK_DRILL_DATABASE_URL="$(op read 'op://Dokk/rocket-server-ci-runner/DOKK_DRILL_DATABASE_URL')"
  DOKK_JWT_SECRET="$(op read 'op://Dokk/rocket-server-ci-runner/DOKK_JWT_SECRET')"
  export DOKK_TEST_DATABASE_URL DOKK_SMOKE_DATABASE_URL DOKK_DRILL_DATABASE_URL DOKK_JWT_SECRET
fi

if [[ -z "${DOKK_TEST_DATABASE_URL:-}" || -z "${DOKK_SMOKE_DATABASE_URL:-}" || -z "${DOKK_DRILL_DATABASE_URL:-}" ]]; then
  echo "ci-linux: set DOKK_TEST_DATABASE_URL, DOKK_SMOKE_DATABASE_URL, and DOKK_DRILL_DATABASE_URL" >&2
  exit 1
fi

git submodule update --init --depth 1 vendor

make check-linux
make citations-check
make ci-lint
cargo check -p dokk-client --target wasm32-unknown-unknown

./scripts/ci-pg-reset.sh "$DOKK_TEST_DATABASE_URL"
DOKK_TEST_DATABASE_URL="$DOKK_TEST_DATABASE_URL" cargo test -p dokk-server
make schema-check
make migration-safety-check

./scripts/ci-pg-reset.sh "$DOKK_SMOKE_DATABASE_URL"
DOKK_DATABASE_URL="$DOKK_SMOKE_DATABASE_URL" ./scripts/server-smoke.sh
DOKK_DATABASE_URL="$DOKK_DRILL_DATABASE_URL" ./scripts/restore-drill.sh

./scripts/deny-check.sh
make web-check PLAYWRIGHT_INSTALL_FLAGS="${PLAYWRIGHT_INSTALL_FLAGS-}"

echo "ci-linux: ALL PASSED"
