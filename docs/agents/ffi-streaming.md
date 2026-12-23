# Lane 1.4 pack — FFI session + streaming (ffi-streaming)

Plan §4 lane 1.4 (design pinned there + `docs/spikes/apple-packaging.md`
Keychain decision). Tier T1. Merge order: after 1.6, before 1.5b.

## Mission

1. `DokkController::login()` → surfaces `DokkLoginPrompt` (approval URL +
   state), drives the existing `dokk_owui::auth::PkceFlow` loopback flow.
2. **`DokkSessionStore` callback seam** (record pre-declared): Swift owns the
   Keychain; Rust loads/saves/clears ONE versioned JSON blob via the callback.
   Why not Rust-side Keychain: ad-hoc signing pins ACLs to a per-build cdhash
   → prompts every rebuild; Data Protection keychain needs entitlements
   ad-hoc can't carry (packaging spike §Keychain).
3. Session-aware controller construction + shared refresh loop (REST + socket
   use the same tokens; `ensure_fresh_session` in owui already single-flights).
4. Streaming: `subscribe(chat_id, listener) -> DokkSubscription`;
   `DokkEventListener::on_event(DokkStreamEvent)` is a SYNC UniFFI callback —
   Sendable, arrives off-main; NEVER call back while holding a Rust lock;
   invoke from the tokio task reading the broadcast. `cancel()` idempotent,
   non-blocking. Map `RealtimeEvent` → flat `DokkStreamEvent` (sequence kept).
5. Completions: real `session_id` = socket.io **sid** from the live
   `SocketIoRealtime` connection (never fabricated; omitted when no socket).
   New-chat FFI entry uses the vendor-native path (`agentic_new_chat`,
   `parent_id:null`, `chat_id` omitted — exemplar: `dokk-cli/src/cmd/ask.rs`).
   TD-4: REST `delta_text()` visibility is unverified on the new-chat path —
   socket path is primary; do not block on REST deltas.

## Owned files (R1 + lane-declared additions)

- `crates/dokk-core/src/ffi/{session,completions,realtime,auths}.rs`
  (session.rs scaffolded + registered by integrator; one exported impl block
  per file, all async via `self.dispatch` — see ffi/mod.rs pattern doc).
- `apple/Bridge/KeychainSessionStore.swift` (NEW, lane-declared) +
  `apple/Bridge/DokkCoreBridge.swift` edits wiring the store/listener.
- Tests in the owned files; `crates/dokk-core` bindgen smoke via `make ffi`.

## Frozen → escalate, never edit (R2)

`ffi/mod.rs`, `lib.rs`, `records.rs` (records pre-declared in `_records.md` —
fields finalized by you IN YOUR FILES), `controller.rs` (if the constructor
seam needs a change, propose the exact diff in escalations), `Package.swift`,
`apple/Shared/DokkBridge.swift` (protocol), `main.rs`, `Cargo.toml`s.

## Read first (context is pulled, not pushed)

- `docs/agents/_invariants.md`, `crates/dokk-core/AGENTS.md`,
  `.claude/commands/port-domain.md` (ffi layer).
- Contracts: `docs/api/domains/{auths,completions,realtime}.json` (jq, never
  the aggregate whole).
- Exemplars: `ffi/completions.rs` (dispatch + mapping), `ffi/controller.rs`
  (runtime seam), `owui/src/auth.rs` (PkceFlow/SessionTokens),
  `owui/src/socketio.rs` (sid, auth rotation), `owui/src/realtime.rs`
  (RealtimeEvent), `apple/Bridge/DokkCoreBridge.swift`.
- `docs/spikes/apple-packaging.md` (Keychain/callback bridge decisions).

## Gates

`make check` (incl. TD-2 gates) + `make ffi` (bindgen smoke) +
`cargo test -p dokk-core` + `swift build` (Bridge compiles against new
bindings). Builds via `scripts/gate.sh`. wasm: dokk-core is native-only;
owui stays wasm-clean (don't touch it beyond reads).

## Traps

- UniFFI 0.33 callbacks are Sendable + off-main; no `block_on` inside the
  runtime; no panics across FFI; flat types only, unit-explicit names.
- `session_id` (wire) = socket sid ≠ PKCE session id. Two different ids.
- Timestamps: session expiry ms (`_unix_ms`), message s, chat ms — explicit.
- Never echo tokens in errors/logs/records (R9); blob crosses only via the
  store callback.
