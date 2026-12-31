#!/usr/bin/env bash
# Build macOS server + CLI release binaries. FFI/app bundles run only when
# xcodebuild is present. Output lands in OUT_DIR (default dist).
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
if [[ -f "$HOME/.cargo/env" ]]; then
  # shellcheck source=/dev/null
  source "$HOME/.cargo/env"
fi

version="$(python3 scripts/version.py current)"
out="${OUT_DIR:-dist}"
mkdir -p "$out"

cargo build --release -p dokk-server -p dokk-cli
target_dir="$(cargo metadata --no-deps --format-version 1 \
  | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')"
bin="$target_dir/release"
"$bin/dokk" --help > /dev/null
cp "$bin/dokk-server" "$out/dokk-server-$version-macos-arm64"
cp "$bin/dokk" "$out/dokk-cli-$version-macos-arm64"

if command -v xcodebuild >/dev/null 2>&1; then
  ./scripts/build-xcframework.sh
  if [[ -d apple/Binaries/DokkCore.xcframework ]]; then
    ditto -c -k --keepParent apple/Binaries/DokkCore.xcframework \
      "$out/dokk-ffi-$version.xcframework.zip"
  fi
else
  echo "release(macos): xcodebuild absent; skipped FFI/app bundles"
fi

echo "release(macos): $out/dokk-{server,cli}-$version-macos-arm64"
