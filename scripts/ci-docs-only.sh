#!/usr/bin/env bash
# Print docs_only=true when the current GitHub event changed only Markdown files.
# Used by CI so docs-only pushes skip the heavy self-hosted jobs. Fail closed.
set -euo pipefail

docs_only=false
files=""

if [[ "${GITHUB_EVENT_NAME:-}" == "pull_request" ]]; then
  : "${GITHUB_BASE_REF:?}"
  git fetch --no-tags origin "${GITHUB_BASE_REF}"
  files="$(git diff --name-only "origin/${GITHUB_BASE_REF}...HEAD")"
elif [[ "${GITHUB_EVENT_NAME:-}" == "push" ]]; then
  before="${GITHUB_EVENT_BEFORE:-}"
  sha="${GITHUB_SHA:-HEAD}"
  if [[ -n "$before" && ! "$before" =~ ^0+$ ]]; then
    if ! git cat-file -e "${before}^{commit}" 2>/dev/null; then
      git fetch --no-tags origin "$before" || true
    fi
    if git cat-file -e "${before}^{commit}" 2>/dev/null; then
      files="$(git diff --name-only "$before" "$sha")"
    fi
  fi
fi

if [[ -n "$files" ]]; then
  docs_only=true
  while IFS= read -r path; do
    [[ -z "$path" ]] && continue
    case "$path" in
      *.md | *.MD) ;;
      *)
        docs_only=false
        break
        ;;
    esac
  done <<< "$files"
fi

printf 'docs_only=%s\n' "$docs_only"
