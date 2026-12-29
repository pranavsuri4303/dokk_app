---
name: dokk-new-branch
description: Create a correctly named branch (feat|fix|chore|docs|refactor|test|build/<slug>) from an up-to-date main, validating the slug per the docs/agents/_playbook.md branch policy.
---

# New branch

Create a new working branch per the `docs/agents/_playbook.md` mandatory git rules.

Input format: `<type>/<slug>` where type is one of `feat`, `fix`, `chore`, `docs`,
`refactor`, `test`, `build`; or just a bare `<slug>` (default type `feat`). If input
is empty, infer a kebab-case slug from the current task and confirm it before creating.

1. **Validate the slug:** must match `^[a-z0-9]+(-[a-z0-9]+)*$` (kebab-case, lowercase,
   2–5 words, no underscores/spaces/date prefixes). Reject anything else and propose a
   corrected slug.
2. **Sync main:**
   ```sh
   git remote get-url origin >/dev/null 2>&1 && git fetch origin || echo "no origin configured — skipping fetch"
   git checkout main
   git remote get-url origin >/dev/null 2>&1 && git pull --ff-only origin main
   ```
   If the pull cannot fast-forward, stop and report; do not merge or rebase silently.
   If the working tree is dirty, report it and ask before stashing.
3. **Create the branch:** `git switch -c <type>/<slug>` from the up-to-date main.
4. **Confirm:** print the new branch name and the HEAD commit (`git log -1 --oneline`),
   and remind that all work on this branch checkpoints via `dokk-checkpoint` and never
   commits directly to main.

Never use `gh` here — it requires an interactive TTY (1Password plugin); if a PR is
wanted later, print the exact `gh pr create ...` command for the user to run in iTerm.
