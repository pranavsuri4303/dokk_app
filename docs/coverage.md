# Coverage matrix — Dokk full-client port of Open WebUI v0.14.3

Generated 2026-12-23 from the actual code (Phase 0.7 initialization; counts
re-verified against `check-wire-coverage.py` in the 2026-12-23 determinism spike).
Each domain is tracked across five layers: **contract** (docs/api/domains/<d>.json),
**owui** (crates/dokk-owui/src/resources/<d>.rs or equivalent), **ffi**
(crates/dokk-core/src/ffi/<d>.rs), **cli** (crates/dokk-cli/src/cmd/<d>.rs),
**ui** (apple/Shared/Features/<D>/ or Shared/Views/).

Legend: **checked** = implemented (✅), **partial** = some contracted endpoints
implemented (counts from `python3 scripts/check-wire-coverage.py`), **stub** =
R6 placeholder returning NotImplemented/Unimplemented (stub), **not started** =
no file exists or empty shell (--). "Pending" endpoints are contracted but not
yet implemented — mining runs ahead of lanes (R3); the wire-coverage gate
enforces implemented ⇒ tested, not contracted ⇒ implemented.

| Domain | Wave | Contract | OWUI Client | FFI | CLI | Native UI |
|---|---|---|---|---|---|---|
| auths | Spine | ✅ | ✅ (PKCE flow in auth.rs: SessionTokens, PkceFlow, ensure_fresh_session, exchange, refresh) | ✅ (auths.rs: login() → DokkLoginPrompt over PkceFlow + await_login + session_state; withSession constructor + DokkSessionStore Keychain seam) | ✅ (login.rs: PKCE + --api-key-stdin; status.rs: whoami probe) | ✅ (SignInView + ChatListModel auth state machine over bridge login()/loginPrompt()/loginState()/logout(); P4 signedOut/signingIn/expired/loginError states; 1.5c) |
| chats | Spine | ✅ | ✅ (ChatsResource: list + page/limit pagination + get + POST /{id} merge update + DELETE→bool + /params /tags PATCH (top-level merge per vendor) + pinned list + children + folder move; DAG flatten_thread; 12 impl / 13 contracted, /list alias pending) | ✅ (chats.rs: list_chats + chat_messages with DAG flattening) | ✅ (chats.rs: list + show thread) | ✅ (ChatListView + ChatStreamView/ChatStreamModel over real DokkCoreBridge: AsyncStream streaming, native delta/reasoning/tool/citation/status/title rows, P4 states + ⌘↩/⌘. + a11y; model picker over fetchModels (1.5c); 24 swift tests) |
| models | Spine | ✅ | partial (2/25 contracted: list + detail GET /api/v1/models/model; OwuiModel, OwuiModelDetail, OwuiAccessGrant, OwuiModelUser; 23 pending) | ✅ (models.rs: list_models) | ✅ (models.rs: list) | skeleton (generated bindings; detail UI later) |
| completions | Spine | ✅ | ✅ (completions.rs: stream_sse, CompletionRequest agentic + agentic_new_chat (parent_id:null, chat_id omitted), ChatChunk; rule-3 quad + new-chat path) | ✅ (completions.rs: send_message threads live socket sid; send_new_message vendor-native path — parent_id:null, chat_id omitted, server-assigned id adopted) | ✅ (ask.rs + verify.rs live suite: session/models/chats PASS vs rocket-server; TD-4 REST 0-chunks confirmed, socket events live) | ✅ (ChatStreamView: send via real bridge, new-chat id adoption from stream, cancel; model picker ✅ 1.5c) |
| realtime | Spine | ✅ | ✅ (SocketIoRealtime over socketio-next =0.2.1 behind native-only `realtime` feature: CONNECT auth, user-join rotation, events:chat join/rejoin, per-emitter envelope variants, sequence gap→Resync; env-gated python-socketio fixture test) | ✅ (realtime.rs: subscribe(chat_id, listener) → DokkSubscription, flat DokkStreamEvent preserving vendor sequences, Resync on gap/overflow; real SocketIoRealtime in XCFramework via realtime feature) | -- | -- |
| folders | Spine | ✅ | ✅ (FoldersResource per vendor routers/folders.py; wire tests) | stub | -- | -- |
| pins | Spine | ✅ | ✅ (PinsResource per vendor routers/pins.py; wire tests) | stub | -- | -- |
| knowledge | 2a-1 | ✅ | partial (1/39 contracted: list; KnowledgeEntry; 38 pending lane 2a-1) | stub | -- | -- |
| prompts | 2a-1 | -- | stub | stub | -- | -- |
| memories | 2a-1 | -- | stub | stub | -- | -- |
| notes | 2a-1 | -- | stub | stub | -- | -- |
| files | 2a-1 | -- | stub | stub | -- | -- |
| search | 2a-1 | -- | stub | stub | -- | -- |
| tasks | 2a-2 | -- | stub | stub | -- | -- |
| utils | 2a-2 | -- | stub | stub | -- | -- |
| channels | 2b-1 | -- | stub | stub | -- | -- |
| comments | 2b-1 | -- | stub | stub | -- | -- |
| notifications | 2b-1 | -- | stub | stub | -- | -- |
| users | 2b-1 | -- | stub | stub | -- | -- |
| groups | 2b-1 | -- | stub | stub | -- | -- |
| teams | 2b-1 | -- | stub | stub | -- | -- |
| images | 2b-2 | -- | stub | stub | -- | -- |
| audio | 2b-2 | -- | stub | stub | -- | -- |
| videos | 2b-2 | -- | stub | stub | -- | -- |
| artifacts | 2b-2 | -- | stub | stub | -- | -- |
| canvases | 2b-2 | -- | stub | stub | -- | -- |
| tools | 2c-1 | -- | stub | stub | -- | -- |
| mcp | 2c-1 | -- | stub | stub | -- | -- |
| skills | 2c-1 | -- | stub | stub | -- | -- |
| functions | 2c-1 | -- | stub | stub | -- | -- |
| evaluations | 2c-1 | -- | stub | stub | -- | -- |
| apps | 2c-1 | -- | stub | stub | -- | -- |
| automations | 2c-2 | -- | stub | stub | -- | -- |
| calendars | 2c-2 | -- | stub | stub | -- | -- |
| pipelines | 2c-2 | -- | stub | stub | -- | -- |
| system_model | 2c-2 | -- | stub | stub | -- | -- |
| templates | 2c-2 | -- | stub | stub | -- | -- |
| sessions | 2c-2 | -- | stub | stub | -- | -- |
| configs | 2c-3 | -- | stub | stub | -- | -- |
| activity | 2c-3 | -- | stub | stub | -- | -- |
| mfa | 2c-3 | -- | stub | stub | -- | -- |
| machines | 2c-3 | -- | stub | stub | -- | -- |
| runtimes | 2c-3 | -- | stub | stub | -- | -- |
| tether | 2c-3 | -- | stub | stub | -- | -- |
| health | 2c-3 | ✅ | stub (HealthResource R6 stub; unauthenticated /health probe lives directly on OwuiClient::health) | stub | ✅ (status.rs uses OwuiClient::health + whoami) | -- |
| analytics | 2c-3 | -- | stub | stub | -- | -- |
| scim | 2c-3 | -- | stub | stub | -- | -- |
| saml | 2c-3 | -- | stub | stub | -- | -- |

## Notes

- **auths** PKCE primitives live in `crates/dokk-owui/src/auth.rs` (not
  `resources/`), with wire-shape tests in `crates/dokk-owui/src/lib.rs` tests.
  The FFI `auths.rs` is an R6 stub because `DokkController::login()` /
  `SessionStore` seam land in Lane 1.4.
- **health** `/health` probe is a direct `OwuiClient::health()` method (anonymous
  auth); the `HealthResource` in resources is an R6 stub for the rest of the domain.
- **completions** FFI has two methods: `send_message` (public, nil session_id) and
  `send_message_with_socket_sid` (Rust-side seam for callers with a socket.io
  connection). The latter is not UniFFI-exported.
- **CLI** `repo_context.rs` is a Phase 3 / M4 stub returning `anyhow::bail!("...")`.
- **CLI** `ask.rs` requires a PKCE session (rule 2 gate before transport call).
- **UI** Lane 1.5a landed generated UniFFI bindings + launchable apps
  (`make app` / `make ios-sim`); `MockDokkBridge` remains behind the chat list
  until Lane 1.5b lands the streaming chat UI over `DokkCoreBridge`.
- **dokk-local** (Phase 3) has no coverage rows here — it is a Mac-native tools
  crate (git browser, PTY, Ollama fallback), not an OWUI domain. Its modules
  (`git.rs`, `pty.rs`, `ollama.rs`) are implemented with tests; FFI wiring is
  Phase 3.
- Contract files in `docs/api/domains/` are source-of-truth for lanes J1 → J2;
  the aggregate `docs/api/openapi-subset.json` is generated by `make contract`
  and is not hand-edited (rule 4 / R3).