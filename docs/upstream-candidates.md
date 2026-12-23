# Upstream candidates — OWUI behavior Dokk addresses (P6)

Living register for the P6 rule "OWUI is not excused": server behavior that
doesn't make sense — even a shipped feature — gets an explicit resolution
(normalize in the owning layer / improve natively / upstream candidate),
never a silent mirror. Every entry cites the SHA-pinned vendor source
(`vendor/open-webui` @ `dd63cdd5`, v0.14.3). Reviewed on every version bump
(plan §7.1): carry unresolved items forward, close entries the new version
fixes. Findings here propagate to the owning contract slice and domain pack
the same day (plan §7.0).

Status values: `normalized` (absorbed in dokk-owui/core), `improved`
(Dokk-native UX better than server), `upstream-candidate` (worth reporting
to open-webui), combinations allowed.

## UC-1 — Pins `created_at` is epoch NANOSECONDS

- Evidence: `vendor/open-webui/backend/open_webui/models/pins.py:33`
  (comment), `:60` (`time.time_ns()` writer).
- Why it's odd: a third timestamp unit in one API family. Chat rows are
  written in seconds (`models/chats.py:749-751`, `int(time.time())`) and the
  list query selects the stored columns directly (`:1757`, `:1787`); the
  nested chat blob timestamp is milliseconds (`Chat.svelte:6268`); messages
  are seconds. No client benefits from ns precision on a pin. The full unit
  inventory is re-verified when the 0.6 slices land.
- Dokk resolution: normalize ns→s in `dokk-owui` pins resource; FFI record
  names unit-explicit (R5). Status: `upstream-candidate` (pending 1.2 lane
  implementation).

## UC-2 — Unknown/inaccessible chat GET/POST returns 401, not 404

- Evidence (all at the pinned SHA; details DIFFER per route):
  - GET `/{id}`: 401 + `ERROR_MESSAGES.NOT_FOUND`
    (`vendor/open-webui/backend/open_webui/routers/chats.py:1645`,
    `backend/open_webui/constants.py:79`).
  - POST `/{id}`: 401 + `ERROR_MESSAGES.ACCESS_PROHIBITED`
    (`routers/chats.py:1718-1722`) — NOT `NOT_FOUND`.
  - GET `/{id}/pinned` and POST `/{id}/pin`: 401 + `ERROR_MESSAGES.DEFAULT()`
    (empty detail) (`routers/chats.py:2040`, `:2061`).
  - DELETE genuinely 404s (`:1997-2001`).
  - Auth layer emits the SAME 401 status before handlers run:
    `INVALID_TOKEN`/`UNAUTHORIZED` (`utils/auth.py:435`, `:531-532`,
    `:569-570`) and `ACCESS_PROHIBITED` for an unverified user
    (`:620-625`) — identical detail to the POST handler case.
- Why it's odd: status alone cannot distinguish "chat gone" from "session
  expired", and on POST the detail body cannot either — `ACCESS_PROHIBITED`
  means both "chat inaccessible" (handler) and "user unverified" (auth).
- Dokk resolution (Phase 0.4 `DokkError` mapping; wire-test every variant):
  - `NOT_FOUND` → "chat unavailable" UI, no re-login.
  - `INVALID_TOKEN`/`UNAUTHORIZED` → session refresh / re-auth (rule 2).
  - empty detail (`DEFAULT`) on the pinned/pin routes → "chat unavailable"
    (only the handler emits empty there).
  - `ACCESS_PROHIBITED` → AMBIGUOUS: resolve with an authenticated
    session-validity check first; session valid → "chat unavailable",
    session dead/unverified → re-auth. Never map it blind either way.
  Status: `upstream-candidate` (distinct status/detail per failure class).

## UC-3 — Chat pin is a toggle-only route

- Evidence: `vendor/open-webui/backend/open_webui/routers/chats.py:2046-2061`
  (`POST /{id}/pin` toggles; no unpin route).
- Why it's odd: non-idempotent toggle makes retries and multi-device races
  flip state; no way to express desired end-state.
- Dokk resolution: UI reads current state via `GET /{id}/pinned`
  (`routers/chats.py:2032-2033`) before toggling; optimistic updates
  reconcile from server truth. That read (and the toggle itself) can 401
  with empty detail — handle per UC-2. Status: `upstream-candidate`
  (idempotent pin/unpin).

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

> Provenance: head-start J1 mining drafts (2026-12-23; 302/302 draft
> file:line refs machine-verified). Register citations re-verified against
> the pinned submodule in lane review. Slices land in `docs/api/domains/`
> at Phase 0.6 with content-anchor re-verification.
