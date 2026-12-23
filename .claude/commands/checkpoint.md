---
description: Run the full pre-commit gate (fmt, clippy, tests, token check) and prepare an atomic Conventional Commit on the current feature branch. Refuses to commit to main after bootstrap.
---

Create a checkpoint commit following the CLAUDE.md git rules. Work through these steps
in order and stop at the first failure — never commit on a red gate.

1. **Branch guard.** Run `git branch --show-current`.
   - If the branch is `main`: refuse to commit. The only exception is the initial
     bootstrap commits of a freshly initialized repo. Tell the user to run
     `/new-branch <type>/<slug>` first.
   - Otherwise continue on the current branch.

2. **Gate** (from the repo root; `source "$HOME/.cargo/env"` if cargo is missing):
   ```sh
   make check
   ```
   Single source of truth — fmt, clippy, nextest+doctests, tokens, contract
   slices, secrets, citations, wire coverage, comment ratchet, realtime,
   swift-format, shellcheck. Use `scripts/gate.sh make check` when other lanes
   are building. Capture the exit code honestly (`set -o pipefail` or redirect
   to a file — a piped `| tail` masks failure).
   If any step fails, print the failure, do NOT commit, and propose the minimal fix.
   Do not "fix" failures by loosening lints, deleting tests, or adding
   `#[allow]`/`unsafe_code` exceptions without asking.

3. **Secret scan of the staged/unstaged diff:** grep the diff for `sk-`, `tskey-`,
   bearer tokens, PKCE verifiers, `.env` contents, and private keys. If any appear in
   non-ignored files, abort and report. Never stage `.env` or key material.

4. **Compose the commit.** Inspect `git status` and `git diff`.
   - Propose how to split changes into atomic commits; stage accordingly
     (explicit paths, never `git add -A` blindly).
   - Message: Conventional Commits — `feat|fix|chore|docs|refactor|test(scope):
     imperative summary` plus a short body only if the "what" is not obvious.
   - Show the proposed message, then create the commit. No `Co-Authored-By` unless the
     repo's existing commits use one.

5. **Report.** Summarize: branch, gate results per step, commit hash and message, and
   anything left uncommitted. Do not push; pushing is the user's call (and `gh`
   commands are never run non-interactively — print them instead).

User arguments (optional, may refine scope or message): $ARGUMENTS
