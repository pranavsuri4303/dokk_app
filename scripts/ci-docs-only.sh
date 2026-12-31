#!/usr/bin/env bash
# Print docs_only=true when the current GitHub event changed only Markdown files.
# Kept as a thin wrapper around scripts/ci-classify.sh.
set -euo pipefail
"$(dirname "$0")/ci-classify.sh" | awk -F= '$1 == "docs_only" { print }'
