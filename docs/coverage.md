# Coverage matrix — current product

Status as of 2026-12-25. Layers: **contract** (`docs/api/domains/<d>.json`),
**server** (`crates/dokk-server`), **owui** (`crates/dokk-owui`), **ffi**
(`crates/dokk-core`), **cli** (`dokk`), **Apple UI**, **web**.

Legend: ✅ implemented · partial = some contracted endpoints · stub = R6
`NotImplemented`/`Unimplemented` · -- = no surface. Wire-coverage gate
(`make wire-coverage-check`) enforces implemented ⇒ tested. The per-domain
report from `check-wire-coverage.py` misattributes split child files
(`docs/architecture.md` known checker approximations); trust this matrix and
the source files, not the phantom `impl=0` rows.

## Landed surfaces

| Domain | Contract | Server | OWUI client | FFI | CLI | Apple UI | Web |
|---|---|---|---|---|---|---|---|
| auths | ✅ | ✅ signup/signin/PKCE/keys/sessions | ✅ PKCE in `auth.rs` | ✅ login/session/logout | ✅ `login` / `status` | ✅ SignInView + session | ✅ email/password |
| chats | ✅ | ✅ CRUD + DAG | ✅ 12/13 (`/list` alias pending) | ✅ list + flattened messages | ✅ list/show | ✅ list + stream | ✅ list + stream |
| models | ✅ | ✅ | partial 2/25 (list + detail) | ✅ `list_models` | ✅ list | ✅ picker | ✅ picker |
| completions | ✅ | ✅ agentic loop server-side | ✅ SSE + rule-3 quad | ✅ send / new-chat | ✅ `ask` (TD-6: REST-only) | ✅ stream | ✅ stream |
| realtime | ✅ | ✅ socketioxide | ✅ Socket.IO | ✅ subscribe | -- | ✅ via bridge | ✅ `/ws/socket.io` |
| folders | ✅ | ✅ | ✅ | stub | -- | -- | -- |
| pins | ✅ | ✅ | ✅ | stub | -- | -- | -- |
| knowledge | ✅ | ✅ + pgvector retrieval | partial 1/39 (list) | stub | -- | -- | -- |
| files | ✅ | ✅ | stub | stub | -- | -- | -- |
| prompts | ✅ | ✅ | stub | stub | -- | -- | -- |
| tools | ✅ | ✅ | stub | stub | -- | -- | -- |
| connections | ✅ | ✅ | stub | stub | -- | -- | -- |
| configs | ✅ | ✅ | stub | stub | -- | -- | -- |
| groups | ✅ | ✅ | stub | stub | -- | -- | -- |
| users | ✅ | ✅ admin | stub | stub | -- | -- | -- |
| health | ✅ | ✅ | `/health` on `OwuiClient`; resource stub | stub | ✅ `status` | -- | -- |

## Still stub on the client

OWUI/FFI stubs remain for memories, notes, search, tasks, utils, channels,
comments, notifications, teams, images, audio, videos, artifacts, canvases,
mcp, skills, functions, evaluations, apps, automations, calendars, pipelines,
system_model, templates, sessions, activity, mfa, machines, runtimes, tether,
analytics, scim, saml. Those domains are also outside the v1 server backlog
in `docs/plans/server-port.md` unless a later wave names them.

## Notes

- Chat history is a DAG; flatten in `dokk-owui` before UniFFI or web render.
- Web talks REST + socket.io to `dokk-server`. Apple talks UniFFI → `dokk-owui`.
- CLI `ask` needs a PKCE session. New-chat text is socket-only (TD-6).
- Apple apps use `DokkCoreBridge`. `MockDokkBridge` is test/gallery only.
- Design-system galleries: web `/gallery`, Apple DEBUG `--gallery`.
- Aggregate contract `docs/api/openapi-subset.json` is generated (`make contract`).
