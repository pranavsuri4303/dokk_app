#!/usr/bin/env bash
# Build Linux release artifacts (dokk-server + dokk-cli) for the current commit.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
# shellcheck source=/dev/null
source "$HOME/.cargo/env" 2>/dev/null || true

version="$(python3 scripts/version.py current)"
out="${OUT_DIR:-build/release/v$version}"
mkdir -p "$out"

cargo build --release -p dokk-server -p dokk-cli
target_dir="$(cargo metadata --no-deps --format-version 1 \
  | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')"
bin="$target_dir/release"
"$bin/dokk" --help > /dev/null

tar -czf "$out/dokk-server-$version-linux-x86_64.tar.gz" -C "$bin" dokk-server
tar -czf "$out/dokk-cli-$version-linux-x86_64.tar.gz" -C "$bin" dokk
echo "release(linux): $out/dokk-{server,cli}-$version-linux-x86_64.tar.gz"
