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

# Release token: prefer a fine-grained PAT stored in 1Password
# (op://Dokk-Release/dokk-release/GITHUB_RELEASE_TOKEN); otherwise fall back to
# the local `gh` login. CI never uses this — it uses the ephemeral GITHUB_TOKEN.
if [[ -z "${GH_TOKEN:-}" ]] && command -v op >/dev/null 2>&1; then
  token="$(op read 'op://Dokk-Release/dokk-release/GITHUB_RELEASE_TOKEN' 2>/dev/null || true)"
  if [[ -n "$token" ]]; then
    export GH_TOKEN="$token"
  fi
fi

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

notes="$(mktemp)"
existing="$(mktemp -d)"
trap 'rm -rf "$notes" "$existing"' EXIT
python3 scripts/version.py notes "$tag" > "$notes"

if [[ "${1:-}" == "--dry-run" ]]; then
  echo "publish: DRY-RUN — would publish $tag from $out ($(find "$out" -maxdepth 1 -type f | wc -l | tr -d ' ') files):"
  ( cd "$out" && find . -maxdepth 1 -type f | sort | sed 's#^\./#  #' )
  exit 0
fi

if gh release view "$tag" >/dev/null 2>&1; then
  echo "publish: release $tag exists — carrying forward assets built elsewhere"
  gh release download "$tag" --dir "$existing" --clobber
  for f in "$existing"/*; do
    [ -f "$f" ] || continue
    base="$(basename "$f")"
    case "$base" in manifest.json|SHA256SUMS) continue ;; esac
    [ -e "$out/$base" ] || cp "$f" "$out/$base"
  done
  python3 - "$out" <<'PYNEST'
import json, pathlib, sys
out = pathlib.Path(sys.argv[1])
m = json.loads((out / "manifest.json").read_text())
m["artifacts"] = sorted(
    p.name for p in out.iterdir()
    if p.is_file() and p.name not in ("manifest.json", "SHA256SUMS")
)
(out / "manifest.json").write_text(json.dumps(m, indent=2) + "\n")
PYNEST
  ( cd "$out" && find . -maxdepth 1 -type f ! -name 'SHA256SUMS*' -exec shasum -a 256 {} + | sort -k2 > SHA256SUMS )
fi
files=()
while IFS= read -r f; do files+=("$f"); done < <(find "$out" -maxdepth 1 -type f | sort)

if gh release view "$tag" >/dev/null 2>&1; then
  echo "publish: release $tag exists — uploading/updating assets (clobber)"
  gh release upload "$tag" "${files[@]}" --clobber
  case "$version" in
    *-*) gh release edit "$tag" --notes-file "$notes" --prerelease ;;
    *)   gh release edit "$tag" --notes-file "$notes" ;;
  esac
else
  args=()
  case "$version" in *-*) args+=(--prerelease) ;; esac
  gh release create "$tag" "${files[@]}" --title "Dokk $tag" --notes-file "$notes" "${args[@]}"
fi
echo "publish: $tag published"
gh release view "$tag" --json url,assets --jq '"url: \(.url)\nassets: \([.assets[].name] | join(", "))"'
