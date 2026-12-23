#!/usr/bin/env bash
# R9 deterministic gate: scan tracked files for real credential shapes.
# Patterns are value-shaped (not field names) so docs mentioning "sk-..."
# as a placeholder do not trip it. Runs in make check and CI.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

patterns=(
  '(^|[^A-Za-z0-9])sk-[A-Za-z0-9_-]{20,}' # API keys (left boundary: not "task-...")
  'eyJ[A-Za-z0-9_-]{15,}\.[A-Za-z0-9_-]{15,}\.' # JWTs
  'tskey-[A-Za-z0-9-]{10,}'        # Tailscale keys
  '-----BEGIN [A-Z ]*PRIVATE KEY-----'
)

fail=0
for p in "${patterns[@]}"; do
  # --exclude: the scan patterns themselves and the vendored server (pinned,
  # upstream-owned, never shipped in Dokk artifacts).
  if git grep -nIE -e "$p" -- . ':!vendor' ':!scripts/secret-scan.sh'; then
    echo "secret-scan: FAIL — pattern '$p' matched above" >&2
    fail=1
  fi
done

if [[ $fail -eq 0 ]]; then
  echo "secret-scan: clean"
fi
exit $fail