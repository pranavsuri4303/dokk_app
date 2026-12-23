# Spike: Rust Socket.IO client crate vs hand-roll (2026-12-23)

Scope: decide whether Dokk should adopt a Rust Socket.IO client crate instead of
hand-rolling an EIO4 / Socket.IO-v5 **websocket-only** client on tokio-tungstenite.
Inputs: `docs/plans/audit-2026-12-23.md` §1/§3, vendor Open WebUI at
`dd63cdd5ee1124ca10ac73bdea8fae7744dc5be5`, shallow clones under
`/tmp/spike-socketio/`, live probe against python-socketio 5.16.2 + python-engineio 4.15.1.

Repo was not modified. Scratch artifacts:
- `/tmp/spike-socketio/{rust-socketio,sioc-rs,tf-rust-socketio}` (shallow clones)
- `/tmp/spike-socketio/server.py`, `/tmp/spike-socketio/venv` (python-socketio 5.16.2, engineio 4.15.1, aiohttp)
- `/tmp/spike-socketio/probe-next` (socketio-next 0.2.1 probe; bins `probe-next`, `tls`, `heartbeat`)

## Requirements checklist (from audit §1/§3)

| Requirement | socketio-next 0.2.1 | sioc 0.5.0/0.6.0 | tf-rust-socketio 0.9.4 |
|---|---|---|---|
| WS-only direct connect, no polling | Yes — `TransportType::Websocket` → `build_websocket()` over the websocket (no HTTP polling handshake) | Yes — `Transport::WebSocket` → `websocket::handshake` | Yes — `TransportType::Websocket` → `build_websocket` (sync/async) |
| Auth dict on CONNECT (`{"token": JWT}`) | Yes — `.auth(json!{...})`, `.auth_with(fn)` | Yes — `SocketBuilder::auth(&json)` | Yes — `.auth(json!{...})` |
| Fresh token on reconnect (rotation) | **Yes** — `auth_with` is awaited before *every* connect/reconnect | **No** — fixed payload, "an `auth` callback" explicitly Not implemented (`docs/parity.md:19`) | Partial — `on_reconnect` callback can return new `auth` (`ReconnectSettings::auth`) |
| Event `events` with JSON envelope | Yes — `.on("events", ...)`, payload args as `serde_json::Value` | Yes (typed derive; `Value` fields possible) | Yes — callbacks |
| Emit with bool/object ACK (`events:chat`, `user-join`) | Yes — `emit_with_ack(...).await` → `Payload::arg::<bool>(0)`, `arg::<Value>(0)` | Yes — typed `AckHandle`, derive `AckType` (bool/object structs) | Yes — callback-based `emit_with_ack` |
| Server ping every 25s, client replies pong (EIO4) | Yes — automatic (`engineio/socket.rs:123-134`), verified in probe | Yes — automatic heartbeat in engine reader | Yes — engineio heartbeats |
| rustls TLS preferred | Yes — default `rustls` feature: ring + webpki-roots; optional `platform-verifier`, `native-tls`; PEM root override | Yes — default `rustls-tls`: aws-lc-rs + rustls-platform-verifier (heavier C build) | **No** — native-tls only, reqwest 0.12, tungstenite 0.21 |
| Reconnect with backoff | Yes — socket.io-client backo2 (1s→5s, 0.5 jitter), `reconnection_attempts`, `reconnect_on_disconnect` | Yes — `ReconnectionConfig` (same defaults) | Yes — `backoff` crate, `on_reconnect` |
| Async runtime | Tokio (optional blocking on private runtime) | Tokio | Tokio (optional sync) |
| `unsafe` in our code policy | Own workspace `unsafe_code = "forbid"`; no unsafe in crate | 2 `unsafe` blocks in crate (`sioc/src/payload.rs:128`, `engine/websocket.rs:202`) | none in own source |
| MSRV / edition | 1.85 / edition 2024 (Dokk declares 1.80; local toolchain 1.100.1) | 1.89 / edition 2024 | none / edition 2021 |
| License | MIT | MIT OR Apache-2.0 | MIT |
| Latest release / last commit | 0.2.1 (2026-11-21) / 2026-11-22 | 0.5.0 crates.io (Jul 20); repo 0.6.0 unreleased, last commit 2026-12-15 | 0.9.4 (2026-12-08) / 2026-12-08 |
| Stars / downloads / open issues | 0★ / 909 (495 for 0.2.1) / 0 | 10★ / 13.4k / 4 (1 real + 3 dep PRs) | 1★ / 22.2k / 7 (incl. bugs #17, #11, #9) |
| Crate maturity | Very new repo (created 2026-11-07), 3 releases; but 8.3k LOC, 15 integration test files, ~185 tests, CI Linux/macOS/Windows + JS-client differential conformance tests, deny.toml, MSRV CI | ~6.9k LOC + proc-macro crate, Bun/TS reference-server e2e tests, active, docs/parity | 12.7k LOC fork of rust_socketio, Chinese docs, CI weaker, old deps |

## Recommendation

**Adopt `socketio-next = "=0.2.1"`** (exact pin, `default-features = false, features = ["rustls"]`)
behind the existing `dokk_owui::realtime::Realtime` trait and a native-only Cargo feature
(`cfg(not(target_arch = "wasm32"))`). Confidence: **medium-high** (protocol/TLS requirements
verified live against python-socketio 5.16.2; main risk is crate age/bus factor, mitigated by
exact pin + wrapper isolation).

If the team rejects depending on a 6-week-old 0.2.x crate, fall back to hand-rolling the
websocket-only EIO4/v5 client behind the same trait (~800–1200 lines + tests, the 500–1000
estimate from Audit D plus heartbeat/reconnect/auth-fn).

## Evidence: live probe (socketio-next 0.2.1 vs python-socketio 5.16.2)

Server: aiohttp + `socketio.AsyncServer(async_mode="aiohttp", ping_interval=1, ping_timeout=1)`,
`attach(app, socketio_path="ws/socket.io")`, logging every HTTP request; connect handler
validates `auth["token"]`; handlers for `events:chat` (returns `True`), `user-join`
(returns `{"id","name"}`), `trigger-drop` (`sio.disconnect(sid)`). Client: `ClientBuilder`
with `.path("/ws/socket.io/").transport_type(TransportType::Websocket)`,
`.reconnection(true).reconnect_on_disconnect(true)`, `.auth_with(|| json!({"token": current}))`.

Observed (logs saved in `/tmp/spike-socketio/server.log`, run twice including after pinning
python-engineio 4.15.1):
1. **Websocket-only**: server saw only `HTTP GET /ws/socket.io/?EIO=4&transport=websocket upgrade=websocket`
   — one GET per connection, zero polling requests.
2. **CONNECT auth**: `CONNECT #1 ... auth={"token": "tok-A"}`.
3. **`events` event**: handler received the exact Open WebUI envelope
   `{chat_id, message_id, data:{type:"response:completion", data:{...}}}` via `Payload::args()`.
4. **Boolean ack**: `emit_with_ack("events:chat", {chat_id, data:{type:"join"}}, 5s)` →
   `args=[Bool(true)]`, `arg::<bool>(0) == Ok(true)`.
5. **Object ack**: `emit_with_ack("user-join", {"auth":{"token":"tok-B"}}, 5s)` →
   `args=[Object {"id":"user-1","name":"pranav",...}]`.
6. **Reconnect with fresh token**: after server-side `sio.disconnect(sid)`
   (`IoServerDisconnect`; requires `reconnect_on_disconnect(true)`), client emitted
   `Reconnecting { attempt: 1, delay: 119ms }` → `Connected` with new sid; server logged
   `CONNECT #2 ... auth={"token": "tok-B"}` — `auth_with` re-evaluated with the rotated token.
7. **Heartbeat**: with server ping_interval=1s/ping_timeout=1s, client idled 4.5s across ~4
   pings, remained connected, and a subsequent `events:chat` ack still returned `Bool(true)`.
8. **TLS (rustls)**: local CA-signed cert + `https://127.0.0.1` + `.tls_config(TlsConfig::with_root_certificates_pem(ca_pem))`
   connected over WSS, received `events`, clean disconnect (`TLS OK`). (First attempt with a
   self-signed leaf cert failed rustls correctly with `InvalidCertificate(CaUsedAsEndEntity)`.)

Caveat found: events the server emits *before* the Socket.IO `CONNECT` packet are discarded
while socketio-next waits for CONNECT (`actor.rs:1005-1035`). python-socketio with
`always_connect=False` sends CONNECT after the connect handler returns, so an `emit` inside
`connect` would be lost. Open WebUI's `connect`/`_join_user` (vendor `socket/main.py:742-800`)
does **not** emit any events on connect (only `enter_room user:{id}`), so this does not affect
Dokk today; note it as a known limitation / upstream-fix candidate.

## Details per candidate

### socketio-next 0.2.1 (s00d/rust-socketio) — winner
- Repo: https://github.com/s00d/rust-socketio, crates.io `socketio-next`, MIT, rust-version 1.85,
  edition 2024. Workspace lints `unsafe_code = "forbid"`; no unsafe in crate.
- Origin: successor of the rust_socketio 0.6 fork (history/contributors carried over); big
  rewrite: single connection actor + ordered event task, runtime `on`/`off`, awaitable acks
  both ways, connection-state recovery, auth_fn, params_fn, metadata inspector, blocking API.
- Key APIs (paths in `/tmp/spike-socketio/rust-socketio/crates/socketio-next/src/`):
  - `TransportType::Websocket` (`transport_type.rs:7-8`), `.transport_type()` (`builder.rs:309`)
  - `.auth()` (`builder.rs:252`), **`.auth_with()`** (`builder.rs:259`) evaluated per attempt inside timeout, panics contained (`actor.rs:880-899`)
  - `.path("/ws/socket.io/")` (`builder.rs:222`, trailing slash normalised)
  - `.emit_with_ack(event, data, timeout)` (`client.rs:317`) returns `Payload`; `Payload::arg` (`protocol/payload.rs:90`)
  - `.on/once/on_any/on_state_change`, `off_listener(ListenerId)` (`client.rs:337-368`); `Client` is `Clone` + cheap handle
  - `.reconnect_on_disconnect(true)` (`builder.rs:358`), `.reconnection_delay*`, `.reconnection_attempts`; backo2 ported (`backoff.rs`)
  - TLS: default `rustls` feature = `rustls 0.23` ring + `webpki-roots`; optional `platform-verifier`; optional `native-tls`; `TlsConfig` From rustls ClientConfig or PEM (`engineio/tls.rs`)
  - Heartbeat: server Ping answered with Pong off the read path (`engineio/socket.rs:123-134`); ping timeout = ping_interval + ping_timeout
  - Redaction: auth shown as `***` in Debug, query values redacted (`redact.rs`, `builder.rs:96-110`)
- Risks: repo created 2026-11-07, 0 stars, 909 crate downloads, only 3 releases (0.1.0,
  0.2.0, 0.2.1) and a breaking 0.1→0.2; 0.2.1 pins the API. Single-maintainer (Pavel Kuzmin/s00d)
  but backed by substantial test suite (15 it test files, ~185 tests, in-process fake servers,
  Node differential conformance corpus, JS parity codecs) and CI on 3 OSes. No maintenance
  history longer than ~6 weeks.
- Not WASM-compatible (tokio/tungstenite/reqwest) → must be target-cfg-gated as audit §3 assumes.

### sioc (Stanley5249/sioc-rs) — viable runner-up, gaps vs requirements
- Async tokio client, receiver-loop API (`SocketSender`/`SocketReceiver`, bounded channels),
  typed `#[derive(EventType/AckType/EventRouter)]` proc macros (sioc-macros), docs/parity
  explicit about gaps.
- WS-only: `Transport::WebSocket` (`sioc/src/engine/mod.rs:44-45`) does direct websocket
  handshake (`engine/websocket.rs:handshake`), no polling.
- Auth: `SocketBuilder::auth(&value)` must be JSON object; sent again on reconnection with the
  same fixed bytes (`sioc/src/client.rs:354-366`). **No auth callback** (`docs/parity.md:19`),
  so reconnect-after-token-rotation needs wrapper work: tear down/re-create socket/client with
  fresh auth, or manually manage reconnect. That collides with the 15-min access-token lifetime
  and the 30s server auth sweep.
- Acks: `emit` returns `AckHandle` when event type declares ack; `AckHandle::timeout(dur)`;
  server→client acks via `acknowledge(id, ack)`; bool/object acks require deriving `AckType`
  structs (no ergonomic untyped `.emit_with_ack(name, Value)` path; raw `DynEvent` exists).
- TLS: default `rustls-tls` = rustls 0.23 **aws-lc-rs** + rustls-platform-verifier +
  tokio-tungstenite native roots; reqwest 0.13. Heavier C build than ring; platform verifier
  means self-signed/custom CA not trivial (custom `WebSocketConnector` + custom reqwest client
  exposed, so possible).
- Maturity: 10★, 3 forks, 13.4k downloads, active (Dec 15 2026), MIT/Apache-2.0. crates.io
  latest 0.5.0 (Jul 2026); README says 0.6 is installed from `main`, so we would need a git
  dependency or stay on 0.5.0. MSRV 1.89, edition 2024. 4 open issues (3 dep-bump PRs, real
  issue #58: typed emits allow reserved names). 2 `unsafe` blocks in crate source.
- Tests: e2e against Bun/TypeScript socket.io reference server; no python-socketio probe run
  in this spike (timebox).

### tf-rust-socketio 0.9.4 (A2C-SMCP) — reject
- Fork of rust_socketio with server→client ack, reconnect headers, close reasons; Chinese docs;
  internal to A2C-SMCP, 1★, 22k downloads, active Dec 2026.
- **TLS is native-tls only**: `engineio/Cargo.toml:22,27,34` (reqwest 0.12 native-tls,
  tokio-tungstenite 0.21 native-tls, native-tls 0.2.12 mandatory) and `socketio/Cargo.toml:28`.
  No rustls feature; would fail the "rustls preferred" requirement and adds openssl/system TLS
  + old tungstenite/reqwest majors. On iOS, native-tls 0.2 is not a good XCFramework story.
- Features present: `TransportType::Websocket` (`builder.rs:495`), `.auth()` (`builder.rs:385`),
  `on_reconnect` callback can update auth (`builder.rs:~240-270`), client `emit_with_ack`
  callback-based (`client.rs:618`), async callbacks via boxed futures (clunky), reconnect
  backoff via `backoff` crate. Open bugs: #17 outstanding acks not cleared on reconnect,
  #11 manual disconnect race, #9 upgrade close code. No unsafe in own source.

## What a hand-roll would still need if socketio-next is adopted

The crate replaces EIO4/SIO-v5 framing, websocket transport, heartbeat, ack IDs, reconnect
backoff. Still ours to build:
1. **Dependency/feature plumbing**: `socketio-next = "=0.2.1"` optional under
   `cfg(not(target_arch = "wasm32"))`, `rustls` feature only; keep `Realtime` trait and
   `UnimplementedRealtime` for wasm; bump workspace `rust-version` 1.80 → 1.85 (toolchain
   stable 1.100.1 already satisfies; CI unchanged).
2. **`SocketIoRealtime` implementing `Realtime`**: `connect(&SessionTokens)`, `join_chat(&str)`,
   `events()` broadcast; clone-able `Client` handle; explicit disconnect/cancel; map
   `ConnectionState`/errors to `OwuiError`; wrap events into `RealtimeEvent` (decoding below).
3. **Open WebUI event-envelope decoding + sequence handling** (independent of transport):
   `events` → `response:completion` deltas (`response.output_text.delta`,
   `reasoning_text.delta`, `function_call_arguments.delta`), `chat:completion` snapshots and
   `done`, output items (`function_call`, `function_call_output`), `source` citations,
   `status` / `chat:message:error` / `chat:title` / `chat:active` / `chat:runs:cancel` /
   `chat:message:follow_ups`, monotonic-sequence gap/dup → resync.
4. **Token rotation**: shared latest-access-token store read by `auth_with` (re-evaluated on
   every reconnect); emit `user-join {"auth":{"token": new}}` with object ack `{id,name}` to
   rotate in place; refresh via `/api/v1/auths/sessions/refresh` before 15m expiry and update
   store; on 30s server auth sweep (`IoServerDisconnect`) reconnect picks up fresh token —
   requires `.reconnect_on_disconnect(true)`; avoid `session:refresh` (cookie-only).
5. **Room resubscription on reconnect**: after every `Connected(auth sweep/network drop)`,
   re-emit `events:chat {chat_id, data:{type:"join"}}` for active chats (server rooms are
   per-sid) and handle bool ack; `user:{id}` room auto-join in server connect handler is not
   our job but verify.
6. **Policy/knobs**: websocket-only `.path("/ws/socket.io/")`, `.transport_type(Websocket)`,
   connect timeout (~20s default), reconnection delay/max/attempts, TLS config (default
   webpki-roots should trust Tailscale's public Let's Encrypt cert for
   rocket-server.falcon-lydian.ts.net; allow PEM/custom TlsConfig if self-signed), proxy env
   handling (`no_proxy` if desired), redact tokens in our tracing/Debug.
7. **Tests**: contract tests against python-socketio 5.16.2 WS-only (the probe scenario as a
   test fixture), reconnect with rotated token, chat-room resubscribe after reconnect,
   heartbeat idle, boolean/object ack timeout/error, envelope decode + sequence gap/dup,
   wasm target compile without native feature, iOS/macOS XCFramework cross-build check
   (`aarch64-apple-ios`, `aarch64-apple-ios-simulator`) because ring/rustls/reqwest cross-build
   was not exercised in this spike (macOS native probe only).
8. **UniFFI surface**: subscribe/cancel handle and broadcast → sync callback listener per audit
   §3; never `block_on` the runtime.

## Integration cost estimate (adopt socketio-next)

- Wrapper + feature/cfg gating + build plumbing: ~0.5–1 day (small: connect/join/emit-with-ack
  + state mapping; crate API matches the probe).
- Token rotation plumbing (shared token store + auth_with + user-join + refresh hook):
  ~0.5–1 day including tests.
- Room resubscribe + reconnect handling + error mapping: ~0.5 day.
- Event envelope decoding + sequence resync: ~1–2 days (required either way; independent of
  crate).
- Tests (mock/real python-socketio fixture, iOS cross-compile validation): ~0.5–1 day.
Total ~3–5 dev-days including event decode, ~2–3 days for transport/wrapper alone. Added
dependencies are small in the existing graph (Dokk already pins reqwest 0.13, rustls, ring,
aws-lc-rs, hyper, tokio; probe tree is 111 normal deps total; new direct crates:
tokio-tungstenite 0.30, tungstenite 0.30, webpki-roots, hyper-util, bytes, base64 0.23).

## Open residual risks / follow-ups

- Very young crate: pin `=0.2.1`, wrap behind `Realtime`; if maintenance stalls, vendor/fork
  (MIT) or hand-roll — wrapper isolation makes either cheap. Re-evaluate at next spike if >3
  months without release.
- iOS XCFramework cross-compilation with ring/rustls requwest/hyper not verified here; verify
  in Phase 1 build (`cargo check --target aarch64-apple-ios`).
- Pre-CONNECT event drop (socketio-next discards events before Socket.IO CONNECT; python-socketio
  `always_connect=False` ordering). Harmless for OWUI today (verified connect handler emits
  nothing); if OWUI adds connect-time emits, fix upstream or buffer in wrapper.
- Live rocket-server smoke test (real tailnet TLS cert, 25s ping cadence, auth sweep) remains
  to be done in the app milestone; local probe already covers the protocol path.
