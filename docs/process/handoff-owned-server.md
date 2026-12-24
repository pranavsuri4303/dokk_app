# Handoff — owned-server phase (after Phase R)

Written at the Phase R close (2026-12-24). Phase R (architecture refactor,
no behavior change) is **complete and merged to `main`**. This handoff
prepares the next phase — the owned Rust server + database + web app
(`docs/plans/scope-2026-12-23-full-stack.md`). **Do not start Step 3
(server build) without explicit user approval.** Read first: `CLAUDE.md`,
`docs/architecture.md`, `docs/plans/scope-2026-12-23-full-stack.md`,
`docs/infra-inventory.md`, `docs/agents/_invariants.md`.

## State at handoff

- `main` head `24c4d54` (Phase R close). All 8 split lanes merged ff-only
  (auth, socketio, transport+mock, resources, client+completions+realtime,
  ffi session+realtime, local git, apple atomic UI) plus the R1 gate batch
  and four gate fixes. User pushes (`git push origin main`); never run
  `gh` non-interactively (1Password TTY).
- Gates green: `make check` (16 steps), `swift build` + `swift test`
  (25 tests), WASM check (`cargo check -p dokk-owui --target
  wasm32-unknown-unknown`). nextest 276 passed / 1 skipped. Behavior
  identical before/after Phase R.
- Baselines tightened post-split: file-length 7 grandfathered,
  ui-atomicity empty, module-deps 1 baselined edge
  (`realtime/rt_trait.rs → crate::auth`), comment-density 227 files.
- Architecture reference: `docs/architecture.md` (layers, seams, module
  map, dependency rules, UI taxonomy, checker approximations).

## Module map the server can import

The owned server reuses the **domain types**, not the client tangle.
Phase R separated them so the server imports clean modules:

- **Domain** (`dokk-owui`): `chats` (DAG flatten — `History`, `ChatDoc`,
  `RawMessage`, `flatten_thread`; rule 1 timestamp units), `error`
  (`OwuiError`), `realtime/{envelope,events}` (event shapes), wire types
  in `resources/*/types.rs` and `completions/types.rs`.
- **Application**: `client` (`OwuiClient` use-cases), `completions`
  (request/SSE), `resources/*` impl.
- **Infrastructure** (client-side; server replaces with its own):
  `transport`, `auth` (PKCE loopback/refresh), `socketio` engine, `mock`.

The server will need its own crate(s) (`dokk-domain`/`dokk-server` were
deferred in Phase R — A3). Import the domain types; do not copy the
client infrastructure. The five contract rules now govern the internal
client↔owned-server API. Vendor `vendor/open-webui` (SHA `dd63cdd5`,
v0.14.3) is the behavioral reference and migration source — never modify
it; ground every contract field in vendor source (`x-source`) or a
recorded live observation.

## Inventory pointers

`docs/infra-inventory.md` (live observation 2026-12-23) is the migration
source of truth. Re-observe before staging/cutover (WAL size and session
rows move while the service runs). Key facts:

- rocket-server: Ubuntu 26.04, 4 CPU / 18 GiB, Tailscale `100.76.171.30`,
  SSH as `pranav` works; **passwordless sudo NO** (interactive TTY needed
  for systemd/ufw/root crontab).
- Open WebUI: bare-metal systemd `open-webui.service`, `/home/pranav/open-webui`
  + `.venv` (Python 3.11), `127.0.0.1:8080` → tailscale serve `:8443`
  (tailnet only). Admin `pranasuri@icloud.com` (sole user).
- **`ENV` is NOT `prod`** (unset → vendor default `dev`); `/openapi.json`
  returns 200 on the tailnet. CLAUDE.md rule 4 assumes prod-disabled —
  verify before relying on it.
- Sidecars named in Path A are **absent**: mcpo, open-terminal, oikb,
  server-side Ollama (configured to localhost:11434 but down). Model
  traffic is the Aliyun-compatible OpenAI endpoint. Mac Ollama is a
  separate local fallback (up, 4 models).
- Adjacent services to NOT break on cutover: `:443` study/drive (drive
  already 502), Samba `:445`, AirPlay (shairport-sync/nqptp/librespot), SSH.

## First ops task — dropped (2026-12-24 amendment)

The operator declared the live instance a **disposable test run**
(`docs/plans/scope-2026-12-24-open-source.md`): no backup, no dated DB
copy, no migrate-from-live, no staging-on-live-copy. The owned server
starts from a **fresh Postgres schema** (OWUI semantics as reference).
The original SQLite/WAL copy procedure is historical (git history);
live-file facts remain in `docs/infra-inventory.md` as observation record.

## Approvals still required

- **Scope/plan approval** for the server phase (full-stack scope approved
  2026-12-23, amended 2026-12-24: open source/MIT, Postgres/Supabase,
  disposable data; Step 3 execution is not started).
- **Interactive sudo TTY** from the user for systemd unit installs, ufw,
  root crontab, process-name inspection (ports 7000/24879).
- **Frozen-file batch OK** with printed diff for any shared-file edits
  beyond the approved R1 batch (`lib.rs`/`mod.rs`, Cargo, Makefile,
  `scripts/**`, `Package.swift`, `DokkBridge.swift`, CI, `_invariants.md`).
- **Cutover approval** — leave adjacent services intact; `/drive` 502 is
  pre-existing, not caused by cutover.
- CLI live checks need `dokk login` again (stored PKCE session expired,
  HTTP 401).

## Carry-forward hard rules / traps

- Five contract rules; P2 wire types never cross UniFFI/SwiftUI; extend
  `Transport`/`RealtimeTransport`/`DokkSessionStore`, never replace.
- `session_id` = live socket sid, never fabricated; `sk-` keys REST-only;
  new-chat deltas socket.io-only (UC-9). Message SECONDS / chat
  MILLISECONDS / pin NANOSECONDS; unknown chat ⇒ 401.
- Swift callbacks off-main ⇒ `@MainActor`; never block main on async FFI;
  cancel subscriptions off-lock. DEBUG-sim `FileSessionStore` behind the
  seam.
- Zero secrets in logs/fixtures/git; `~/.zshenv` + `~/.config/git/config`
  read-only; never commit to main; Conventional Commits; checkpoint only
  after `make check`; `source "$HOME/.cargo/env"` every shell call.
- Findings propagate same-day into `_invariants.md` / packs / plan.

## Phase R follow-ups (recorded, not blocking)

- Restore stripped API docs masked by `missing_docs` allows: lane 4
  (`ChatsResource` struct/`new()`/field docs in `resources/chats.rs`,
  `chats/types.rs`, `models/types.rs`) and lane 7 per-field docs. The
  `# Errors` docs were restored during the merge train; these general
  docs remain (R5 reviewer non-blocking note).
- Fix `check-wire-coverage.py` `domain_of()` to attribute split children
  to the parent module domain (phantom-domain reporting quirk) before
  trusting `docs/coverage.md`. Needs frozen-file OK.
- TD-1 comment-density pass lowers the baselines further.
- A8 (FFI catch-up folders/pins/knowledge), A9 (`ChatListModel.load()`
  swallows errors), A4 (chat-stack merge) are later phases, not Phase R.