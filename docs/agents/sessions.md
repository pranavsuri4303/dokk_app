# sessions domain

Authority: root [`AGENTS.md`](../../AGENTS.md) > [`docs/agents/_invariants.md`](_invariants.md) > this card.
Contract slice: [`docs/api/domains/sessions.json`](../api/domains/sessions.json).

Read-only HTTP surface over a session's durable append-only event log. A Dokk
session id is the chat id (`session_id = chat_id`; never fabricated, rule 3).

## Owns

- `crates/dokk-server/src/sessions/` — `service.rs` (ownership check + cursor read), `routes.rs` (handler + `router()`), `types.rs` (camelCase views), `flow_tests.rs`, `http_tests.rs`.
- `crates/dokk-client/src/resources/sessions.rs` (+ `sessions/tests.rs`) — `SessionEvent` / `SessionEventsPage` wire types and `SessionsResource::list_events`; `crates/dokk-core/src/ffi/sessions.rs` — `DokkSessionEvent` / `DokkSessionEventsPage` + `DokkController::list_session_events`.
- `docs/api/domains/sessions.json`, this card.

## Endpoints

`GET /api/v1/sessions/{id}/events?after_seq=` — returns `{ events: [{ id, sessionId, seq, kind, payload, createdAt }], nextSeq }` with events ordered by ascending `seq`.

## Behavior and current boundary

- The session must be owned by the caller; unknown or foreign sessions are 404 (existence is not leaked). Missing credentials are 401.
- `after_seq` is an exclusive cursor (`seq > after_seq`), optional, non-negative (negative → 400). Omit it to read from the first event (seq 0). `nextSeq` is the last returned event's `seq`, or the supplied cursor on an empty page, or null when the session has no events and no cursor was supplied.
- `seq` is per-session, monotonic from 0, assigned by the log adapter; this domain never assigns or mutates it. Events are append-only facts written by the agent loop and ACP runtime (`tool/call`, `tool/result`, `approval/request`, `approval/decided`, …); `kind`/`payload` are passed through opaquely.
- v1 returns every event after the cursor in one page; a bounded `limit`/`hasMore` pair is deferred. The read path never writes, compacts, or deletes events.
- `createdAt` is ISO 8601 UTC (matches the approvals projection); `seq` and cursor fields are int64.

## Seams

- `ChatStore::get_chat` for ownership; `EventLogStore::list_events` for the durable read. Writer domains own event kinds and payload shapes (`docs/agents/agent.md`, `docs/agents/approvals.md`); this read path stays lossless over stored rows.
- Client seam: `DokkClient::sessions().list_events(session_id, after_seq: Option<i64>)` → `SessionEventsPage { events, next_seq }` (`GET /api/v1/sessions/{id}/events?after_seq=`; `after_seq` omitted when `None`, UUID validated, path segment encoded). Error mapping stays generic (`Http`/`InvalidInput`/`Decode`).
- FFI seam: `DokkController::list_session_events(session_id, after_seq: Option<i64>) -> DokkSessionEventsPage { events: Vec<DokkSessionEvent>, next_seq: Option<i64> }` via `dispatch`. `payload_json` carries the opaque payload as a JSON string; `created_at` is the wire ISO 8601 UTC string (not an epoch). The R6 `list_sessions` stub was replaced by this method.
- Mounted by the integrator via `crate::sessions::routes::router()` in `app_routes.rs`; `AppState.stores.chats` + `AppState.stores.session_events`.

## Gates

`cargo test -p dokk-server` · `cargo test -p dokk-client -p dokk-core` · `make test-db` · `make check` · `make server-smoke`.

## Stop

- Never return events for a session the caller does not own, and never fabricate a session id.
- Do not add writes or orchestration to this read surface (R8); event kinds stay writer-owned — new shapes require contract/card updates in the owning domain.
