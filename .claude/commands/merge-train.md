---
description: Integrator procedure — rebase, gate, review, ff-merge one lane at a time (AUTO-MERGE authorized)
---

# /merge-train

One lane at a time, declared order. AUTO-MERGE user-authorized 2026-12-23.

1. Verify root checkout: `cd /Users/pranav/Developer/dokk_app` (absolute) and
   `git branch --show-current` == main. Agents may have switched root HEAD —
   a push saying "Everything up-to-date" right after a local ff-merge means
   the merge hit the wrong branch.
2. Rebase lane on main (`git -C <lane-worktree> rebase main`). Conflicts in
   frozen files → integrator resolves; lane never resolves its own.
3. Re-run gates in the lane worktree (`source "$HOME/.cargo/env"; make check`
   [+ `swift build`/`swift test` for UI lanes]).
4. Reviewer APPROVE on the lane diff — re-review after ANY conflict resolution
   (approval never survives unreviewed conflict edits). Verify lane tier:
   grep `"model":"…"` from the lane transcript vs the job card.
5. Merge: `git checkout main && git merge --ff-only <lane-branch> && git push
   origin main`. Never force, never direct commits on main. Push failure →
   keep local, print the exact push command for the user.
6. Post-merge on main: `make contract` if slices changed; coverage matrix
   update; cleanup `git worktree remove` (submodule worktrees need
   `submodule deinit --all -f` first, or `--force`), `git branch -d`,
   `git worktree prune`.
7. Next lane. After the wave: hygiene retro (`docs/process/retro-<wave>.md`),
   findings propagate same-day into owning artifacts (P6).