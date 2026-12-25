#!/usr/bin/env bash
# P4.2 deterministic gate: supply-chain checks via cargo-deny (advisories, licenses, bans, sources).
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

command -v cargo >/dev/null 2>&1 || {
  # shellcheck disable=SC1091
  source "$HOME/.cargo/env"
}

cargo deny check
