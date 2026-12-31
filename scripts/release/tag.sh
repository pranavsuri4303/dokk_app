#!/usr/bin/env bash
# Create and push the release tag for the current version (single source:
# Cargo.toml [workspace.package] version). Enforces the release contract:
# clean tree, on main, HEAD == origin/main, tag == version + changelog section
# (scripts/version.py verify-tag), annotated (signed when a signing key is
# configured), never reusing an existing local or remote tag. Pushing the tag
# is what triggers .github/workflows/release.yml.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

version="$(python3 scripts/version.py current)"
tag="v$version"

[[ -z "$(git status --porcelain)" ]] || {
  echo "tag: working tree not clean — commit before tagging" >&2; exit 1; }
branch="$(git rev-parse --abbrev-ref HEAD)"
[[ "$branch" == "main" ]] || {
  echo "tag: releases are tagged on main (currently $branch)" >&2; exit 1; }
git fetch --quiet origin main
[[ "$(git rev-parse HEAD)" == "$(git rev-parse origin/main)" ]] || {
  echo "tag: HEAD is not origin/main — push main first" >&2; exit 1; }
python3 scripts/version.py verify-tag "$tag"
if git rev-parse -q --verify "refs/tags/$tag" >/dev/null; then
  echo "tag: $tag already exists locally — never move a published tag; bump the version instead" >&2
  exit 1
fi
if git ls-remote --exit-code --tags origin "refs/tags/$tag" >/dev/null 2>&1; then
  echo "tag: $tag already exists on origin — never move a published tag; bump the version instead" >&2
  exit 1
fi
case "$version" in
  *-*) echo "tag: $tag is a prerelease (published as GitHub prerelease, never deployed)" ;;
  *)   echo "tag: $tag is a stable release (deploys to production after publish)" ;;
esac
if [[ -n "$(git config --get user.signingkey 2>/dev/null || true)" ]]; then
  git tag -s "$tag" -m "Dokk $tag"
  echo "tag: created signed annotated $tag"
else
  git tag -a "$tag" -m "Dokk $tag"
  echo "tag: created annotated $tag (no user.signingkey configured; set one for signed tags)"
fi
git push origin "refs/tags/$tag"
echo "tag: pushed $tag — release.yml verifies, builds, publishes and (stable) deploys"
