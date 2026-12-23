# Retro + handoff — Phase 1 Rust wedge (2026-12-23)

## Merged to main today (in order)

0.6 contract slices → Explore agent tier → socketio-next =0.2.1 pin (MSRV
1.85, iOS cross-compile verified) → 0.7 CI/gates/worker-kit + release
machinery (`make release`) → worker packs + coverage matrix → disk-budget
gate + shared CARGO_TARGET_DIR → tech-debt register (TD-1..3) → ask new-chat
fix (vendor `parent_id:null` path, live-verified) → TD-4 → app packaging
(Lane 1.5a: launchable DokkMac.app + iOS sim app, `make app`/`make ios-sim`)
→ **1.2 chats/folders/pins → 1.3 models detail → 1.1 socket.io realtime**.

Live status: PKCE login ✅, status/models/chats ✅, ask creates+persists chat
✅ (REST delta visibility = TD-4). Rust wedge COMPLETE; repo clean, origin
synced, ~33 GiB disk free.

## Incidents → root fixes (all landed)

1. **ENOSPC mid-wave**: 5 per-worktree cargo targets (~18 GB) filled the
   volume → gate.sh disk budget (abort <2 GiB, warn <5 GiB) + shared
   CARGO_TARGET_DIR. Integrator must still check disk before waves.
2. **Subagent switched root HEAD** (`git checkout -b` in main checkout) →
   merge misrouted; push said "up-to-date". Fix: worktree-agent prompts must
   confine git ops; integrator verifies root branch before merges; recorded
   in merge-train skill + memory.
3. **Session restart re-ran approved workflow stages** (verify re-spawned for
   already-APPROVE'd lanes) → workflow stopped, verdicts salvaged from
   transcripts, merge train completed manually. **Spike input: stages need
   journal-aware idempotency.**
4. **Piped gate masked failure** (`make check | tail` returns tail's exit) →
   use `set -o pipefail` or redirect to file + check `$?` when gating.
5. **ask 404**: fabricated chat_id vs vendor main.py:1562-1564 → vendor-native
   new-chat path + CLAUDE.md rule-3 amendment + contract metadata (UC-8).

## Next steps (binding order, user directives 2026-12-23)

1. **Spike** (task #6): `docs/spikes/determinism-and-workflow-speed.md` —
   (a) deterministic testing for ALL platforms + tool install list (installs
   approved; token efficiency is a selection criterion) + TD-2 gates +
   per-job skills; (b) in-depth workflow analysis from transcripts
   `~/.claude/projects/-Users-pranav-Developer-dokk-app/*/subagents/workflows/wf_e817762f-a5b/`
   (per-agent tokens/wall-time/retries; extract usage metadata with
   jq/python, never read whole JSONLs) → optimized Wave 2a workflow design
   with pre-cut work + idempotent stages.
2. **Phase 1 remainder** (after spike, user go): 1.4 FFI session+streaming
   (Keychain seam via Swift callback, DokkEventListener, real sid threading,
   new-chat FFI entry — dokk-core ffi/completions.rs:86-88 still fabricates),
   1.5b streaming chat UI, 1.6 live verification (socket round-trip; login
   already done, session stored).
3. **TD-3 demo**: minimum working on macOS/iOS/CLI at the stable point.
4. **TD-1/TD-2**: comment-density pass + deterministic review gates.
5. **Wave 2a** swarm on the optimized machinery; release per wave (§8).

## Open findings for the spike

- Restart idempotency (incident 3); J6/J7 overlap — wire-verifier + reviewer
  both re-read diffs; deterministic gates should front-run both.
- Realtime J7 completed as integrator grep-checks after user stopped the LLM
  review (user prefers deterministic); encode those checks as a script.
- chats slice lacks PATCH /params /tags entries (implemented with vendor
  citations; reviewer non-blocking) — mining pass should append.
- TD-4: REST SSE deltas invisible to CLI on new-chat path while server
  persists the reply — verify socket path first, then REST fallback.