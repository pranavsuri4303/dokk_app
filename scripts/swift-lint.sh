#!/usr/bin/env bash
# Swift style gate — bundled swift-format (Swift 6+ toolchain, zero install).
# Usage: scripts/swift-lint.sh [--fix]
# Excludes generated code: Theme/DokkTheme.swift (gen-tokens.py owns its style)
# and Bindings/ (UniFFI bindgen output). Config: repo-root .swift-format.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

mode=(lint --strict)
[[ "${1:-}" == "--fix" ]] && mode=(format --in-place)

find apple/Shared apple/DesignSystem apple/Bridge apple/macOS apple/iOS \
    apple/GalleryMac apple/GalleryiOS apple/Tests apple/UITests \
    -name '*.swift' -not -name 'DokkTheme.swift' -not -name 'DokkIconCatalog.swift' -print0 \
  | xargs -0 swift format "${mode[@]}"
