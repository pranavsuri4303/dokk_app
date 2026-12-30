# Coverage matrix — current product

Status as of 2026-12-30. Layers: **contract** (`docs/api/domains/<d>.json`),
**server** (`crates/dokk-server`), **client** (`crates/dokk-client`), **ffi**
(`crates/dokk-core`), **cli** (`dokk`), **Apple UI**, **web**.

Legend: ✅ implemented · partial = some contracted endpoints · stub = R6
`NotImplemented`/`Unimplemented` · -- = no surface. Wire-coverage gate
(`make wire-coverage-check`) enforces implemented ⇒ tested. The per-domain
report from `check-wire-coverage.py` misattributes split child files
(`docs/architecture.md` known checker approximations); trust this matrix and
the source files, not the phantom `impl=0` rows.

## Landed surfaces

| Domain | Contract | Server | Client SDK | FFI | CLI | Apple UI | Web |
|---|---|---|---|---|---|---|---|
| auths | ✅ | ✅ signup/signin/PKCE/sessions + styled same-origin approval page | ✅ PKCE + email/password signin | ✅ login / password sign-in / session / logout | ✅ `login` / `status` | ✅ SignInView email/password + PKCE browser | ✅ email/password |
| chats | ✅ | ✅ CRUD + DAG | ✅ 12/13 (`/list` alias pending) | ✅ list + flattened messages | ✅ list/show | ✅ list + stream | ✅ list + stream |
| models | ✅ | ✅ | partial 2/25 (list + detail) | ✅ `list_models` | ✅ list | ✅ picker | ✅ picker |
| completions | ✅ | ✅ agentic loop server-side | ✅ SSE + rule-3 quad | ✅ send / new-chat | ✅ `ask` (TD-6: REST-only) | ✅ stream | ✅ stream |
| realtime | ✅ | ✅ socketioxide | ✅ Socket.IO | ✅ subscribe | -- | ✅ via bridge | ✅ `/ws/socket.io` |
| folders | ✅ | ✅ | ✅ | partial (list/create/rename/move/delete/expanded) | -- | -- | -- |
| pins | ✅ | ✅ | ✅ | ✅ list/pin/unpin | -- | -- | -- |
| knowledge | ✅ | ✅ + pgvector retrieval | partial 1/39 (list) | partial (list) | -- | -- | -- |
| files | ✅ | ✅ | partial 13/16 (raw-content downloads need response headers) | stub | -- | -- | -- |
| prompts | ✅ | ✅ | partial 11/16 (rest are server 501 stubs) | stub | -- | -- | -- |
| tools | ✅ | ✅ | partial 5/7 (tool servers; `/tools/` + specs deferred server-side) | stub | -- | -- | -- |
| connections | ✅ | ✅ per-user CRUD + encrypted keys (AES-256-GCM, write-only) + model discovery (`GET /{id}/models`) + per-user completion resolution (`connections/provider.rs`) | ✅ 5/5 | stub | -- | -- | ✅ Settings → Providers: add from presets, write-only key, fetch models, add to picker |
| configs | ✅ | ✅ | partial 17/32 (rest are server 501 stubs) | stub | -- | -- | -- |
| groups | ✅ | ✅ | partial 9/12 (rest are server 501 stubs) | stub | -- | -- | -- |
| users | ✅ | ✅ admin | partial 8/37 (rest are server 501 stubs) | stub | -- | -- | -- |
| health | ✅ | ✅ | `/health` on `DokkClient`; resource stub | stub | ✅ `status` | -- | -- |

## Dokk-native agentic domains (Waves 1–2)

Server-side surfaces only; client/FFI/UI layers have not started.

| Domain | Contract | Server | Client SDK | FFI | CLI | Apple UI | Web |
|---|---|---|---|---|---|---|---|
| agent | ✅ | ✅ loop/tools/RAG + session-event log; `AgentBackend` seam (native loop + ACP through one executor) + capability registry with approval policy (`auto`/`ask`/`deny`) | -- | -- | -- | -- | -- |
| sessions | ✅ | ✅ owner-checked `GET /api/v1/sessions/{id}/events?after_seq=` read path (unbounded v1 page; `limit` deferred) | ✅ `SessionsResource::list_events` + MockTransport wire tests | ✅ `DokkSessionEvent` / `DokkSessionEventsPage` + `list_session_events` | -- | -- | -- (web still uses live realtime frames; event-log replay UI pending) |
| approvals | ✅ | ✅ durable request/decide/cancel + realtime notices | -- | -- | -- | -- | ✅ approval card + decide |
| acp | partial | ✅ ACP connector + demo agent + approval bridge + permission modes (v2; v1 fallback, real-agent quirks, registry, worktrees deferred) | -- | -- | -- | -- | ✅ tool-call + approval surface + mode selector |
| mcp | ✅ | ✅ live stdio/HTTP client, status/reconnect, `mcp__<server>__<tool>` tools in the loop + capability-policy approval gating (boot reconcile pending) | -- | -- | -- | -- | -- |
| workspaces | ✅ | ✅ CRUD/resources/rename/delete + `workspace_sessions` attach/list/detach | -- | -- | -- | -- | -- |
| workspace-files | ✅ | ✅ read-only list/stat/text/raw/search with path confinement + caps | ✅ `WorkspaceFilesResource` + MockTransport wire tests | ✅ `DokkWorkspaceFile*` records + 5 controller methods | -- | ✅ `WorkspaceFilesView`/`FilePreviewView` + bridge/mock; `make ffi` + `swift build`/`swift test` verified under Xcode 26.6 | ✅ Files inspector + tree, preview (Markdown/text/code/image/PDF/CSV), code viewer, file links (U15–U18) |
| workspace-changes | ✅ | ✅ read-only git changes list + per-file diff (numstat, bounded, path/ref confinement; non-git root honest) | -- (pending) | -- (pending) | -- | -- | ✅ Changes/Diff tab in the Files inspector (unified viewer, status/add/del counts, untracked toggle, error/empty states) |
| search | ✅ | ✅ hybrid lexical + pgvector semantic (`message_embeddings`, embedder backfill/coverage); `workspaces` scope via `workspace_sessions` | -- | -- | -- | -- | -- |
| compaction | ✅ | ✅ summarizer via aux/provider, token meter, shadow-history helper (loop wiring pending) | -- | -- | -- | -- | -- |
| aux-models | ✅ | ✅ catalog/effort validation + resolve helper; compaction consumes the route (loop title/translation pending) | -- | -- | -- | -- | -- |
| forge | ✅ | -- (Mac-local git lane not started) | -- | -- | -- | -- | -- |

## Still stub on the client

Client/FFI stubs remain for memories, notes, search, tasks, utils, channels,
comments, notifications, teams, images, audio, videos, artifacts, canvases,
mcp, skills, functions, evaluations, apps, automations, calendars, pipelines,
system_model, templates, sessions, activity, mfa, machines, runtimes, tether,
analytics, scim, saml. Those domains are also outside the v1 server backlog
in `docs/plans/server-port.md` unless a later wave names them.

## Notes

- Chat history is a DAG; flatten in `dokk-client` before UniFFI or web render.
- Web talks REST + socket.io to `dokk-server`. Apple talks UniFFI → `dokk-client`.
- CLI `ask` needs a PKCE session. New-chat text is socket-only (TD-6).
- Apple apps use `DokkCoreBridge`. `MockDokkBridge` is test/gallery only.
- Design-system galleries: web `/gallery`, Apple DEBUG `--gallery`.
- Aggregate contract `docs/api/openapi-subset.json` is generated (`make contract`).
