---
name: dokk-merge-train
description: Integrator procedure — rebase, gate, and ff-merge lanes in dependency order at a wave-level checkpoint under the deterministic-only merge bar.
---

# Merge train

Lanes merge in dependency order at a wave-level checkpoint. Deterministic-only
merge bar (operator directive 2026-12-24); no mandatory LLM review.

0. **Restart recovery first:** `python3 scripts/wave-journal.py list <wave>` —
   recorded impl/gates/verify verdicts survive session restarts (session history
   does NOT). Salvage verdicts before re-running anything; a
   recorded green gate-bar at the current branch head is valid. Head moved →
   verdict void UNLESS **pure replay**: `git show <prior-head> | git patch-id
   --stable` equals the new head's patch-id AND gates green at the new head →
   the bar carries (deterministic proof). Any content delta or conflict
   resolution → re-run gates.
1. Verify root checkout: `cd /Users/pranav/Developer/dokk_app` (absolute) and
   `git branch --show-current` == main. Agents may have switched root HEAD —
   a push saying "Everything up-to-date" right after a local ff-merge means
   the merge hit the wrong branch. Check disk (`df -k .`): abort waves <2 GiB.
2. Rebase lane on main (`git -C <lane-worktree> rebase main`). Conflicts in
   frozen files → integrator resolves; lane never resolves its own.
3. Re-run gates in the lane worktree (`source "$HOME/.cargo/env"; make check`
   [+ `swift build`/`swift test` for UI lanes] +
   `python3 scripts/check-frozen-files.py --base main --domain <d>`).
4. **Deterministic merge bar (2026-12-24 — no mandatory LLM review):** the gate
   bundle from step 3 is green AND the lane's flow integration tests pass AND
   (server lanes) `scripts/server-smoke.sh` passes. Refactor lanes:
   `scripts/check-refactor-preservation.py --base <base> --pairs <old=new,…>`
   proves code identity. Re-run gates after ANY conflict resolution or content
   delta (pure-replay exception per step 0). LLM review only on explicit operator
   request (`dokk-lane-review`); if run, use the review model tier the operator
   names for that request.
5. Merge at a **wave-level checkpoint**: one operator approval naming every lane
   merge + push for the wave. Then `git checkout main && git merge --ff-only
   <lane-branch> && git push origin main` per lane in dependency order. Never
   force, never direct commits on main. Push failure → keep local, print the
   exact push command for the user.
6. Post-merge: if slices changed, regenerate the aggregate on a short
   `chore/contract-aggregate` branch (`make contract` +
   `make contract-aggregate-check`), ff-merge it the same way — main must never
   drift. Update `docs/coverage.md` with the wire-coverage report counts
   (`python3 scripts/check-wire-coverage.py`); cleanup `git worktree remove`
   (submodule worktrees need `submodule deinit --all -f` first, or `--force`),
   `git branch -d`, `git worktree prune`.
7. Next lane. After the wave: hygiene retro (`docs/process/retro-<wave>.md`),
   findings propagate same-day into owning artifacts (P6).
