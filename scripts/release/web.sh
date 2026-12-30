#!/usr/bin/env bash
# Build the static web bundle (web/build) for the current commit.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

version="$(python3 scripts/version.py current)"
out="${OUT_DIR:-build/release/v$version}"
mkdir -p "$out"

(cd web && npm ci && npm run build)
tar -czf "$out/dokk-web-$version.tar.gz" -C web build
echo "release(web): $out/dokk-web-$version.tar.gz"
