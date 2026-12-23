#!/usr/bin/env bash
# Serialize contended builds across worktrees (plan §5.0): thinking/writing
# stays parallel, cargo/swift builds take turns on one machine-wide lock.
# Usage: scripts/gate.sh <command> [args...]   e.g. scripts/gate.sh make check
# Portable (macOS has no flock): mkdir lock + PID staleness detection.
set -euo pipefail

common_dir="$(git rev-parse --git-common-dir)"
lockdir="$common_dir/dokk-build.lock.d"

# Disk budget (plan §5.0: integrator checks disk before waves; incident
# 2026-12-23: per-worktree targets filled the volume mid-wave). Refuse to
# start a build under 2 GiB free; warn under 5 GiB.
free_kib="$(df -k "$common_dir" | awk 'NR==2 {print $4}')"
if [[ "$free_kib" -lt 2097152 ]]; then
  echo "gate.sh: ABORT — only $((free_kib / 1024)) MiB free; prune target/ dirs first" >&2
  exit 1
fi
if [[ "$free_kib" -lt 5242880 ]]; then
  echo "gate.sh: WARNING — only $((free_kib / 1024)) MiB free" >&2
fi

# Share one cargo target dir across worktrees (deps are the disk hog; the
# build lock above serializes access). Override by exporting CARGO_TARGET_DIR.
main_root="$(cd "$common_dir/.." && pwd)"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$main_root/target}"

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