# Upstream candidates — OWUI behavior Dokk addresses (P6)

Living register for the P6 rule "OWUI is not excused": server behavior that
doesn't make sense — even a shipped feature — gets an explicit resolution
(normalize in the owning layer / improve natively / upstream candidate),
never a silent mirror. Every entry cites the SHA-pinned vendor source
(`vendor/open-webui` @ `dd63cdd5`, v0.14.3). Reviewed on every version bump
(plan §7.1): carry unresolved items forward, close entries the new version
fixes. Findings here propagate to the owning contract slice and domain pack
the same day (plan §7.0).

Status values: `normalized` (absorbed in dokk-client/core), `improved`
(Dokk-native UX better than server), `upstream-candidate` (worth reporting
to open-webui), combinations allowed.

## UC-0 — First-admin signup auto-closes registration

- Evidence: `vendor/open-webui@dd63cdd5 backend/open_webui/routers/auths.py:944-965`
  promotes the first user and `Config.upsert({'ui.enable_signup': False})`.
- Why it's odd: a self-hosted workspace that just created its admin cannot add
  the next person until an operator reopens signup. Env `ENABLE_SIGNUP=true` is
  then overridden by the persisted false.
- Dokk resolution: keep first-user admin bootstrap; leave signup open unless an
  admin disables it. Migration `0011` reopens a persisted false from the old
  close. Default new-account role is `user` (`DOKK_DEFAULT_USER_ROLE`).
  Status: `improved`.

## UC-1 — Pins `created_at` is epoch NANOSECONDS

- Evidence: `vendor/open-webui/backend/open_webui/models/pins.py:33`
  (comment), `:60` (`time.time_ns()` writer).
- Why it's odd: a third timestamp unit in one API family. Chat rows are
  written in seconds (`models/chats.py:749-751`, `int(time.time())`) and the
  list query selects the stored columns directly (`:1757`, `:1787`); the
  nested chat blob timestamp is milliseconds (`src/lib/components/chat/Chat.svelte:6268`); messages
  are seconds. No client benefits from ns precision on a pin. The full unit
  inventory is re-verified when the 0.6 slices land.
- Dokk resolution: normalize ns→s in `dokk-client` pins resource; FFI record
  names unit-explicit (R5). Status: `upstream-candidate` (pending 1.2 lane
  implementation). Owned server: `resource_pins.pinned_at` is
  `timestamptz`; ns never reaches storage (`docs/plans/owned-server-v0.md`, S2).

## UC-2 — Unknown/inaccessible chat GET/POST returns 401, not 404

- Evidence (all at the pinned SHA; details DIFFER per route and per layer;
  paths relative to `vendor/open-webui/backend/open_webui/`):
  - GET `/{id}`: 401 + `NOT_FOUND` = "We could not find what you're looking
    for :/" (`routers/chats.py:1645`, `constants.py:79`).
  - POST `/{id}`: 401 + `ACCESS_PROHIBITED` — chat missing (`chat is None`,
    `routers/chats.py:1718-1722`) AND foreign chat without write access
    (`:1663`, `:1673`). Never `NOT_FOUND`.
  - GET `/{id}/pinned` and POST `/{id}/pin`: 401 + `DEFAULT()` =
    `'Something went wrong :/'` (`routers/chats.py:2040`, `:2061`;
    `DEFAULT = _error_message`, `constants.py:41`, no-arg return `:16-18`).
    NOT an empty string.
  - GET `/share/{share_id}`: 401 + `ACCESS_PROHIBITED` when a user resolved
    but cannot read the share, `INVALID_TOKEN` when `user` is falsy
    (`routers/chats.py:1407-1410`). `get_optional_verified_user`
    (`:142-154`) yields `user=None` both when auth raises (swallowed
    `HTTPException`, `:151`) and for non-`user`/`admin` roles (`:153-154`),
    so an expired/unverified PKCE session surfaces here as `INVALID_TOKEN`
    — same string as an anonymous request.
  - DELETE: 404 + `NOT_FOUND` when not found (`:1997-2001`); 401 +
    `ACCESS_PROHIBITED` when the user lacks `chat.delete` permission
    (`:1990-1994`).
  - Auth layer, session path (fires BEFORE handlers, same 401 status):
    `UNAUTHORIZED` on expired/undecodable token (`utils/auth.py:531-532`);
    literal `'Invalid token'` when the JWT decodes but the user is
    unresolvable or token `typ` is wrong (`:496-499`); `'Not authenticated'`
    when no bearer is present (`:458` — client bug); `ACCESS_PROHIBITED`
    for an unverified user (`:620-625`) — identical detail to the POST/
    DELETE handler cases. `INVALID_TOKEN` (`constants.py:59`) fires on the
    tunnel (`:435`) and API-key (`:569-570`, inside
    `get_current_user_by_api_key`) paths, AND on the share route above
    (`routers/chats.py:1409`) — so a dead PKCE session CAN surface as
    `INVALID_TOKEN` there. On the `/{id}` routes with a valid session it
    does not fire.
- Why it's odd: status alone cannot distinguish "chat gone" from "session
  expired", and `ACCESS_PROHIBITED` means both "chat inaccessible"
  (handler) and "user unverified" (auth) — the detail body cannot either.
- Dokk resolution (Phase 0.4 `DokkError` mapping; wire-test every variant):
  - `NOT_FOUND` → "chat unavailable" UI, no re-login.
  - `UNAUTHORIZED` or literal `'Invalid token'` → session refresh / re-auth
    (rule 2). `'Not authenticated'` → surface as client error, never re-auth.
  - `'Something went wrong :/'` → "chat unavailable" ONLY on the
    pinned/pin routes. The string is generic (also emitted at
    `routers/chats.py:2256`, `:2372`, `:2570`, `:2591`, `:2663`) — never a
    global mapping rule.
  - `ACCESS_PROHIBITED` → AMBIGUOUS: resolve with an authenticated
    session-validity check first; session valid → "chat unavailable",
    session dead/unverified → re-auth. Never map it blind either way.
    Applies to POST `/{id}`, the DELETE permission case, and the share
    route alike.
  - `INVALID_TOKEN` on GET `/share/{share_id}` → if Dokk holds a session,
    run the session-validity check: dead/unverified → re-auth (rule 2);
    valid → "chat unavailable". Anonymous (no session) → sign-in / "chat
    unavailable", never a silent retry.
  - Unmatched detail → generic surfaced error; never silently mapped to
    either bucket.
  Status: `upstream-candidate` (distinct status/detail per failure class).

## UC-3 — Chat pin is a toggle-only route

- Evidence: `vendor/open-webui/backend/open_webui/routers/chats.py:2046-2061`
  (`POST /{id}/pin` toggles; no unpin route).
- Why it's odd: non-idempotent toggle makes retries and multi-device races
  flip state; no way to express desired end-state.
- Dokk resolution: UI reads current state via `GET /{id}/pinned`
  (`routers/chats.py:2032-2033`) before toggling; optimistic updates
  reconcile from server truth. That read (and the toggle itself) can 401
  with the generic `'Something went wrong :/'` detail — handle per UC-2,
  route-scoped. Status: `upstream-candidate` (idempotent pin/unpin).
  Owned server: explicit pin/unpin routes + one `resource_pins` mechanism
  including chats (v0 plan, S6).

## UC-4 — Chat list `sort_by` silently ignores unknown values

- Evidence: `vendor/open-webui/backend/open_webui/models/chats.py:168-175`
  (falls back to `updated_at`; no 422). Shared-folder board DOES 422 in
  workspace mode (`routers/folders.py:745-746`) — inconsistent.
- Dokk resolution: client-side enum of vendor-verified sort keys; never
  send unvalidated strings. Status: `upstream-candidate`.

## UC-5 — `snippet` is always null in list/pinned queries

- Evidence: `vendor/open-webui/backend/open_webui/models/chats.py:1783-1793`,
  `:2275-2283` (never populated by these queries; defaults to `None` at
  `:378`).
- Why it's odd: an advertised response field that is structurally dead.
- Dokk resolution: treat as absent (rule 4); do not render snippet from
  list rows. Status: `normalized`.

## UC-6 — DELETE bodies are bare booleans

- Evidence: `vendor/open-webui/backend/open_webui/routers/chats.py:1976`
  (`response_model=bool`),
  `vendor/open-webui/backend/open_webui/routers/folders.py:1275`
  (`return True`).
- Why it's odd: elsewhere OWUI wraps responses in objects; an observed
  `{"response": true}` shape must not be assumed.
- Dokk resolution: wire tests assert bare bool (R4). Status: `normalized`.

## UC-7 — `access_control = None` is public-read by default

- Evidence: `vendor/open-webui/backend/open_webui/models/access_grants.py:88-110`
  (`access_control_to_grants`: `None` → a `user:*` read grant for every
  resource_type except `file`; `{}` → owner-only, no grants).
- Why it's odd: a NULL/missing `access_control` silently makes a resource
  readable by EVERY authenticated user. For Dokk's multi-user "spaces" this
  is a privacy hole — a chat/folder/knowledge base created without an explicit
  `access_control` is world-readable within the instance.
- Dokk resolution: never rely on the NULL default for user-owned resources.
  Every create/update in a multi-user lane MUST set an explicit
  `access_control` (owner-only `{}` or scoped grants); normalize at the client
  layer and surface a privacy affordance natively (P1). **Blocking review
  rule for multi-user lanes.** Status: `upstream-candidate` (private-by-default).
  Owned server: native `access_grants`, private-by-default from day one —
  root fix (v0 plan, S2).

## UC-8 — Completions 404s for client-fabricated chat ids; vendor-native new-chat path is `parent_id:null` without `chat_id`

- Evidence: `vendor/open-webui/backend/open_webui/main.py:1238`
  (`is_new_chat = 'parent_id' in form_data and form_data['parent_id'] is None
  and not form_data.get('chat_id')`), `:1329-1330` (server assigns
  `metadata['chat_id'] = str(uuid4())`), `:1407-1445` (full DAG history build
  and persist for new chats), `:1562-1564` (existing-chat path raises
  `HTTPException(status_code=404, detail=ERROR_MESSAGES.NOT_FOUND)` when
  `chat_id` does not match any persisted chat).
- Why it's odd: the API has no documented way to create a new chat through
  completions without a pre-existing chat id — the official OWUI API docs
  imply `chat_id` is always required, yet the vendor frontend creates new
  chats by sending `parent_id: null` without `chat_id`. This is the canonical
  path; the server accepts it and assigns a chat_id internally.
- Dokk resolution: `CompletionRequest::agentic_new_chat` uses the
  vendor-native flow (`parent_id: null`, chat_id omitted). The CLI uses this
  whenever `--chat-id` is not supplied. Status: `normalized`
  (Dokk-native constructor) + `upstream-candidate` (consider documenting in
  OWUI API docs — the `parent_id: null` new-chat path is non-obvious from the
  `POST /api/chat/completions` description).

## UC-9 — REST SSE carries zero chunks on the new-chat path while the reply persists

- Evidence: live capture 2026-12-23 (`dokk verify`, rocket-server v0.14.3,
  PKCE session): same new-chat request (`parent_id:null`, chat_id omitted)
  observed on both transports — REST SSE 0 chunks / 0 delta chars in 90 s,
  socket.io 20 events / 16 delta chars with the exact reply. Vendor context:
  `main.py:1774-1775`, `:1808` (REST error-body suppression when
  session_id+chat_id present), `utils/chat.py:234-240` +
  `middleware.py:7279` (stream dispatch / [DONE]); the success-path REST
  generator yields nothing for new chats even with session_id omitted
  (mechanism line-level unverified — live observation is the ground truth).
- Why it's odd: a REST client that follows the documented completions
  contract sees an empty stream for a reply the server persists — silent
  data loss for every non-socket consumer, with no error and no [DONE]
  payload carrying the text.
- Dokk resolution: socket-first streaming (rule 2/3) is the primary path;
  `verify` reports both transports side by side; CLI `ask` socket path
  tracked as TD-6. Status: `improved` (Dokk-native socket streaming +
  explicit TD-4 verdict in completions.json x-dokk-note) +
  `upstream-candidate` (REST SSE should carry the delta stream or the
  socket-only routing should be documented). Owned server: REST SSE
  streams real deltas — fixed at the root (v0 plan, S4); clients stay
  socket-first until updated.

## UC-10 — Storage-layer timestamp chaos (s / ms / ns + read-time normalization)

- Evidence: `models/chat_messages.py:43-61` (`_normalize_timestamp` divides
  by 1000 when `> 10_000_000_000`), `:311-312` (created_at ms for analytics)
  vs `:444` (updated_at always seconds); `models/chats.py:749-750` (chat row
  seconds) vs the ms wire contract; `models/messages.py:185` (channel
  messages `time_ns`); `models/pins.py:60` (ns); `models/chats.py:221`
  (`timer_at` ns).
- Why it's odd: three units across one storage layer, with a heuristic
  read-time repair — a value written in the wrong unit is silently
  reinterpreted, and analytics straddle both ranges (`models/chats.py:2200`).
- Dokk resolution: owned server stores `timestamptz` exclusively; unit
  conversion happens only at the wire edge (contract v1: message SECONDS,
  chat MILLISECONDS). Status: `upstream-candidate` (owned-server fix, v0
  plan S2).

## UC-11 — No referential integrity; manual cascade orchestration

- Evidence: `models/auths.py:27-37` (auth↔user coupled by convention, no
  FK); bare `user_id` Text columns across resource tables;
  `models/users.py:916-952` (user deletion manually traverses chats,
  comments, notifications, views, pins, grants, tasks, memberships).
- Why it's odd: integrity lives in application code; a missed table in the
  deletion walk orphans rows, and polymorphic joins have no CHECKs.
- Dokk resolution: real FKs with deliberate ON DELETE behavior on every
  relationship; CHECK constraints on polymorphic type columns. Status:
  `upstream-candidate` (owned-server fix, v0 plan S2).

## UC-12 — JSON grab-bag columns hold queried/structured data

- Evidence: `models/chats.py:195-248` (`meta` queried via subscript:
  `internal`, `parent_chat_id`, `type`, `folder_status`, …);
  `models/chat_messages.py:272-319` (`data` stores `childrenIds` redundantly
  while reads reconstruct it from parent links, `:593-604`);
  `models/files.py:18-31` (`data.content` can be megabytes; reads need
  `defer(File.data)`); `models/users.py:150-188` (`oauth`/`scim` queried via
  subscript).
- Why it's odd: index-hostile queries, redundant DAG state that can drift,
  and row bloat that forces column-deferral hacks.
- Dokk resolution: queried fields become columns; `childrenIds` derived,
  never stored; extracted file content out of the metadata row; identity
  providers a proper table when OAuth lands. Status: `upstream-candidate`
  (owned-server fix, v0 plan S2/S6).

## UC-13 — Fresh-schema baggage bundle (keys, locking, tags, soft-delete, avatar)

- Evidence: `models/users.py:961` (inserting an API key deletes the old one
  — one key per user); `models/auths.py:278-295` (`session_stamp`
  compare-and-swap fails if any concurrent write touches password/stamp/mfa);
  `models/tags.py:84` (tag id derived from sanitized name; composite PK
  `(id, user_id)`); soft-delete inconsistency (`models/users.py:182-183`
  archived_at/by vs `models/channels.py:61-65` archived+deleted vs `models/chats.py:207`
  bare `archived` bool); `models/users.py:191,236-240`
  (`profile_image_url` defaults to a route pattern, not a URL).
- Why it's odd: each forces workaround code (key rotation destroys
  integrations, CAS retries, rename-unsafe tag ids, three delete semantics,
  avatar URLs that are actually API routes).
- Dokk resolution: multiple named keys + individual revocation;
  `credentials.version` optimistic concurrency; uuid tag PK +
  `unique(user_id, name)`; one soft-delete pattern (`archived_at`);
  avatar = real URL or file reference. Status: `upstream-candidate`
  (owned-server fixes, v0 plan S2/S3).

> Wave C findings (2026-12-25): vendor admin guards return 401 for
> authenticated non-admins (routers/users.py, routers/groups.py) — Dokk
> normalizes to 403 (authenticated-but-forbidden semantics); vendor
> `GET /groups/id/{id}/info` leaks any group to any verified user — Dokk
> 404s non-members; vendor `get_admin_user` raises 401 for admins on
> non-`/all` file routes — Dokk 403.

> Provenance: head-start J1 mining drafts (2026-12-23; 302/302 draft
> file:line refs machine-verified). Register citations re-verified against
> the pinned submodule in lane review. Slices land in `docs/api/domains/`
> at Phase 0.6 with content-anchor re-verification.
