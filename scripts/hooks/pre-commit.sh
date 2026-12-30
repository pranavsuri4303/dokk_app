#!/usr/bin/env bash
# Repo-local pre-commit (P1.3): fast subset of make check on staged files.
# The full gate stays at the checkpoint (scripts/gate.sh make check).
# Install: git config core.hooksPath scripts/hooks
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

branch="$(git symbolic-ref --short HEAD 2>/dev/null || echo detached)"
[[ "$branch" != "main" ]] || { echo "pre-commit: refusing to commit directly to main" >&2; exit 1; }
if [[ "$branch" != detached ]] && ! grep -qE '^(feat|fix|chore|docs|refactor|test|build|cursor)/[a-z0-9]+(-[a-z0-9]+)*$' <<< "$branch"; then
  echo "pre-commit: branch '$branch' violates feat|fix|.../<kebab-slug>" >&2
  exit 1
fi

mapfile -t staged < <(git diff --cached --name-only --diff-filter=ACM)
((${#staged[@]})) || exit 0

./scripts/secret-scan.sh

staged_rs=()
staged_sh=()
for f in "${staged[@]}"; do
  [[ "$f" == *.rs ]] && staged_rs+=("$f")
  [[ "$f" == *.sh ]] && staged_sh+=("$f")
done

((${#staged_rs[@]} == 0)) || rustfmt --edition 2021 --check "${staged_rs[@]}"
if ((${#staged_sh[@]})) && command -v shellcheck >/dev/null 2>&1; then
  shellcheck "${staged_sh[@]}"
fi
