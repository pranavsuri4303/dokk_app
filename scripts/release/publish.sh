#!/usr/bin/env bash
# Publish the locally built release (build/release/v<version>/) to GitHub
# Releases. Used when CI runners are unavailable/backlogged; the tag workflow
# remains the automated path and is idempotent against an existing release.
#
# Usage: scripts/release/publish.sh [--dry-run]
# Requires: clean tree at the release commit, annotated tag v<version> on HEAD,
# a completed `make release` output dir, and an authenticated `gh` CLI.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

version="$(python3 scripts/version.py current)"
tag="v$version"
out="build/release/$tag"

[[ -f "$out/manifest.json" && -f "$out/SHA256SUMS" ]] || {
  echo "publish: missing $out artifacts — run 'make release' first" >&2; exit 1; }
[[ -z "$(git status --porcelain)" ]] || {
  echo "publish: working tree not clean — commit before publishing" >&2; exit 1; }
head="$(git rev-parse HEAD)"
tag_commit="$(git rev-parse "$tag^{commit}" 2>/dev/null || true)"
[[ -n "$tag_commit" && "$tag_commit" == "$head" ]] || {
  echo "publish: tag $tag missing or not on HEAD ($head); create it first:" >&2
  echo "  git tag -a $tag -m 'Dokk $tag' && git push origin $tag" >&2; exit 1; }

mapfile -t files < <(find "$out" -maxdepth 1 -type f | sort)
notes="$(mktemp)"
trap 'rm -f "$notes"' EXIT
python3 scripts/version.py notes "$tag" > "$notes"

if [[ "${1:-}" == "--dry-run" ]]; then
  echo "publish: DRY-RUN — would publish $tag from $out ($((${#files[@]})) files):"
  printf '  %s\n' "${files[@]#"$out"/}"
  exit 0
fi

if gh release view "$tag" >/dev/null 2>&1; then
  echo "publish: release $tag exists — uploading/updating assets (clobber)"
  gh release upload "$tag" "${files[@]}" --clobber
  gh release edit "$tag" --notes-file "$notes"
else
  args=()
  case "$version" in *-*) args+=(--prerelease) ;; esac
  gh release create "$tag" "${files[@]}" --title "Dokk $tag" --notes-file "$notes" "${args[@]}"
fi
echo "publish: $tag published"
gh release view "$tag" --json url,assets --jq '"url: \(.url)\nassets: \([.assets[].name] | join(", "))"'
