# Coverage matrix — Dokk full-client port of Open WebUI v0.14.3

Generated 2026-12-23 from the actual code (Phase 0.7 initialization).
Each domain is tracked across five layers: **contract** (docs/api/domains/<d>.json),
**owui** (crates/dokk-owui/src/resources/<d>.rs or equivalent), **ffi**
(crates/dokk-core/src/ffi/<d>.rs), **cli** (crates/dokk-cli/src/cmd/<d>.rs),
**ui** (apple/Shared/Features/<D>/ or Shared/Views/).

Legend: **checked** = implemented (✅), **stub** = R6 placeholder returning
NotImplemented/Unimplemented (stub), **not started** = no file exists or empty shell (--).

| Domain | Wave | Contract | OWUI Client | FFI | CLI | Native UI |
|---|---|---|---|---|---|---|
| auths | Spine | ✅ | ✅ (PKCE flow in auth.rs: SessionTokens, PkceFlow, ensure_fresh_session, exchange, refresh) | stub (auths.rs: Unimplemented) | ✅ (login.rs: PKCE + --api-key-stdin; status.rs: whoami probe) | -- |
| chats | Spine | ✅ | ✅ (ChatsResource: list + paginated list + get; ChatListEntry, ChatDoc, History, flatten_thread) | ✅ (chats.rs: list_chats + chat_messages with DAG flattening) | ✅ (chats.rs: list + show thread) | stub (ChatListView, ChatListModel with MockDokkBridge; lane 1.5) |
| models | Spine | ✅ | ✅ (ModelsResource: list; OwuiModel) | ✅ (models.rs: list_models) | ✅ (models.rs: list) | stub (mirror types in DokkBridge.swift; lane 1.5) |
| completions | Spine | ✅ | ✅ (completions.rs: stream_sse, CompletionRequest, ChatChunk; rule-3 quad enforced) | ✅ (completions.rs: send_message + send_message_with_socket_sid) | ✅ (ask.rs: streaming with real DAG context) | -- |
| realtime | Spine | ✅ | ✅ (realtime.rs trait + EventEnvelope/RealtimeEvent; socketio.rs R6 stub) | stub (realtime.rs: Unimplemented) | -- | -- |
| folders | Spine | ✅ | stub | stub | -- | -- |
| pins | Spine | ✅ | stub | stub | -- | -- |
| knowledge | 2a-1 | ✅ | ✅ (KnowledgeResource: list; KnowledgeEntry) | stub | -- | -- |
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
- **UI** currently uses hand-written mirror types in `DokkBridge.swift` behind
  `MockDokkBridge`; Lane 1.5 replaces both with generated UniFFI bindings +
  bridge implementation.
- **dokk-local** (Phase 3) has no coverage rows here — it is a Mac-native tools
  crate (git browser, PTY, Ollama fallback), not an OWUI domain. Its modules
  (`git.rs`, `pty.rs`, `ollama.rs`) are implemented with tests; FFI wiring is
  Phase 3.
- Contract files in `docs/api/domains/` are source-of-truth for lanes J1 → J2;
  the aggregate `docs/api/openapi-subset.json` is generated by `make contract`
  and is not hand-edited (rule 4 / R3).