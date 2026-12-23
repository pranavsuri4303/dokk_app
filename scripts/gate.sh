#!/usr/bin/env bash
# Serialize contended builds across worktrees (plan §5.0): thinking/writing
# stays parallel, cargo/swift builds take turns on one machine-wide lock.
# Usage: scripts/gate.sh <command> [args...]   e.g. scripts/gate.sh make check
# Portable (macOS has no flock): mkdir lock + PID staleness detection.
set -euo pipefail

common_dir="$(git rev-parse --git-common-dir)"
lockdir="$common_dir/dokk-build.lock.d"

acquire() {
  while ! mkdir "$lockdir" 2>/dev/null; do
    # Steal the lock only if its holder is dead (kill -9 / crashed agent).
    if [[ -f "$lockdir/pid" ]]; then
      holder="$(cat "$lockdir/pid" 2>/dev/null || true)"
      if [[ -n "$holder" ]] && ! kill -0 "$holder" 2>/dev/null; then
        echo "gate.sh: stealing stale lock from dead pid $holder" >&2
        rm -rf "$lockdir"
        continue
      fi
    fi
    sleep 2
  done
  echo $$ > "$lockdir/pid"
}

release() { rm -rf "$lockdir"; }
trap release EXIT INT TERM

acquire
"$@"