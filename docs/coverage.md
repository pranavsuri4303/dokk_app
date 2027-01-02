# Coverage matrix — current product

Status as of **2027-01-02** (release **v0.4.1**, `main` @ `40683fe`). Layers:
**contract** (`docs/api/domains/<d>.json`), **server** (`crates/dokk-server`),
**client** (`crates/dokk-client`), **ffi** (`crates/dokk-core`), **cli** (`dokk`),
**Apple UI**, **web**.

Legend: ✅ implemented · **partial** = some contracted endpoints · **stub** = R6
`NotImplemented`/`Unimplemented` (module present) · **--** = no surface / no
`resources/<d>.rs` or FFI module yet. Wire-coverage gate (`make wire-coverage-check`)
enforces implemented ⇒ tested. The per-domain report from `check-wire-coverage.py`
misattributes split child files (`docs/architecture.md` known checker
approximations); trust this matrix and the source files, not phantom `impl=0`
rows on landed domains.

For remaining work and dispatch order see the [live queue](plans/live-queue.md).

## Landed surfaces

| Domain | Contract | Server | Client SDK | FFI | CLI | Apple UI | Web |
|---|---|---|---|---|---|---|---|
| auths | ✅ | ✅ signup/signin/PKCE/sessions + styled same-origin approval page | ✅ PKCE + email/password signin | ✅ login / password sign-in / session / logout | ✅ `login` / `status` | ✅ SignInView email/password + PKCE browser | ✅ email/password |
| chats | ✅ | ✅ CRUD + DAG | partial 12/13 (`/list` alias pending) | ✅ list + flattened messages | ✅ list/show | ✅ list + stream | ✅ list + stream |
| models | ✅ | ✅ | partial 2/25 (list + detail) | ✅ `list_models` | ✅ list | ✅ picker | ✅ ranked searchable picker |
| completions | ✅ | ✅ agentic loop server-side | ✅ SSE + rule-3 quad | ✅ send / new-chat | ✅ `ask` (TD-6: REST-only) | ✅ stream | ✅ stream |
| realtime | ✅ | ✅ socketioxide | ✅ Socket.IO | ✅ subscribe | -- | ✅ via bridge | ✅ `/ws/socket.io` |
| folders | ✅ | ✅ | ✅ | partial (list/create/rename/move/delete/expanded) | -- | -- | -- |
| pins | ✅ | ✅ | ✅ | ✅ list/pin/unpin | -- | -- | -- |
| knowledge | ✅ | ✅ + pgvector retrieval | partial 1/39 (list) | partial (list) | -- | -- | -- |
| files | ✅ | ✅ | partial 13/16 (raw-content downloads need response headers) | stub | -- | -- | -- (no upload/management UI; workspace browser covers read paths) |
| prompts | ✅ | ✅ | partial 11/16 (rest are server 501 stubs) | stub | -- | -- | -- |
| tools | ✅ | ✅ | partial 5/7 (tool servers; `/tools/` + specs deferred server-side) | stub | -- | -- | -- |
| connections | ✅ | ✅ per-user CRUD + encrypted keys (AES-256-GCM, write-only) + model discovery (`GET /{id}/models`) + per-user completion resolution (`connections/provider.rs`) | partial 5/6 (discovery missing) | stub | -- | -- | ✅ Settings → Providers: presets, write-only key, fetch models, add to ranked picker |
| configs | ✅ | ✅ | partial 17/32 (rest are server 501 stubs) | stub | -- | -- | -- |
| groups | ✅ | ✅ | partial 9/12 (rest are server 501 stubs) | stub | -- | -- | -- |
| users | ✅ | ✅ admin | partial 8/37 (rest are server 501 stubs) | stub | -- | -- | -- |
| health | ✅ | ✅ | `/health` on `DokkClient`; `HealthResource` stub | stub | ✅ `status` | -- | -- |

## Dokk-native agentic domains

Server-first; client/FFI/UI land per lane. Rows below match `check-wire-coverage.py`
at the pin (e.g. **sessions** 1/1 tested, **workspace-files** 5/5).

| Domain | Contract | Server | Client SDK | FFI | CLI | Apple UI | Web |
|---|---|---|---|---|---|---|---|
| agent | ✅ | ✅ loop/tools/RAG + session-event log; `AgentBackend` seam (native loop + ACP through one executor) + capability registry with approval policy (`auto`/`ask`/`deny`) | -- | -- | -- | -- | -- |
| sessions | ✅ | ✅ owner-checked `GET /api/v1/sessions/{id}/events?after_seq=` (unbounded v1 page; `limit` deferred) | ✅ `SessionsResource::list_events` + wire tests | ✅ `DokkSessionEvent` / `DokkSessionEventsPage` + `list_session_events` | -- | -- | -- (live socket frames only; **no event-log replay UI**) |
| approvals | ✅ | ✅ durable request/decide/cancel + realtime notices | -- | -- | -- | -- | ✅ approval card + decide (**no replay/history UI**) |
| acp | partial | partial: v2 per turn + demo agent + approval bridge + request-scoped modes; no v1 fallback, cancel or resume | -- | -- | -- | -- | ✅ tool-call + approval surface + mode selector |
| mcp | ✅ | ✅ live stdio/HTTP client, status/reconnect, `mcp__<server>__<tool>` in loop + capability-policy approval gating (**lazy registration** on demand; boot reconcile pending) | stub (`McpResource`) | stub | -- | -- | -- |
| workspaces | ✅ | ✅ CRUD/resources/rename/delete + `workspace_sessions` attach/list/detach | -- | -- | -- | -- | partial: Files/Diff lists workspaces with `sessionIds`; no management UI |
| workspace-files | ✅ | ✅ read-only list/stat/text/raw/search with path confinement + caps | ✅ `WorkspaceFilesResource` + wire tests | ✅ `DokkWorkspaceFile*` + five controller methods | -- | ✅ `WorkspaceFilesView` / `FilePreviewView` + bridge | ✅ Files inspector + tree, preview, code viewer, file links (U15–U18) |
| workspace-changes | ✅ | ✅ read-only git changes list + per-file diff (numstat, bounded, path/ref confinement; non-git root honest) | -- (**pending**) | -- (**pending**) | -- | -- | ✅ Changes/Diff tab (unified viewer, status counts, untracked toggle, empty/error states) |
| search | ✅ | ✅ hybrid lexical + pgvector semantic (`message_embeddings`, embedder backfill/coverage); `workspaces` scope via `workspace_sessions` | stub (`SearchResource`) | stub | -- | -- | -- |
| compaction | ✅ | ✅ manual summarize via aux/provider; **chars/4 token estimate**; `shadow_history` helper (**agent loop wiring pending**) | -- | -- | -- | -- | -- |
| aux-models | ✅ | ✅ catalog/effort validation + resolve helper; compaction consumes route (loop title/translation pending) | -- | -- | -- | -- | -- |
| forge | ✅ | -- (Mac-local only; git status/diff/log/branches exist, forge operations pending) | -- | -- | -- | -- | -- |

## Client: stub modules vs absent lanes

**Stub modules** (`crates/dokk-client/src/resources/<d>.rs` exists; methods return
`NotImplemented` with a wave hint): memories, notes, search, tasks, utils, channels,
comments, notifications, teams, images, audio, videos, artifacts, canvases, mcp,
skills, functions, evaluations, apps, automations, calendars, pipelines,
system_model, templates, activity, mfa, machines, runtimes, tether, analytics, scim,
saml, **health** (`HealthResource`; use `DokkClient` `/health` instead).

Compare the [SDK modules](../crates/dokk-client/src/resources/mod.rs) with
the [FFI modules](../crates/dokk-core/src/ffi/mod.rs). Workspaces, workspace
changes, compaction and aux-models have neither. Agent execution stays on the
server and forge stays Mac-local.

## Notes

- Chat history is a DAG; flatten in `dokk-client` before UniFFI or web render.
- Web talks REST + socket.io to `dokk-server`. Apple talks UniFFI → `dokk-client`.
- CLI `ask` needs a PKCE session. TD-6 describes the vendor's socket-only new-chat path.
- Apple apps use `DokkCoreBridge`. `MockDokkBridge` is test/gallery only.
- Design-system galleries: web `/gallery`, Apple DEBUG `--gallery`.
- Aggregate contract `docs/api/openapi-subset.json` is generated (`make contract`).