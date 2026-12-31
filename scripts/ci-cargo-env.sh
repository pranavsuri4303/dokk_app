#!/usr/bin/env bash
# Point Cargo at a target directory outside the checkout when the self-hosted
# cache directory is writable. git clean does not delete that directory.
# Usage: ci-cargo-env.sh dev|wasm|release
set -euo pipefail

kind="${1:-dev}"
case "$kind" in
  dev | wasm | release) ;;
  *)
    echo "ci-cargo-env: kind must be dev, wasm, or release" >&2
    exit 1
    ;;
esac

root="/srv/gha-dokk/ci-cache"
dir="$root/target-$kind"
if mkdir -p "$dir" 2>/dev/null && [[ -w "$dir" ]]; then
  target="$dir"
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
