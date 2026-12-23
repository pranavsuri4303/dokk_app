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
- Why it's odd: a third timestamp unit in one API family (chat list rows =
  seconds, nested chat blob = milliseconds, messages = seconds, pins =
  nanoseconds). No client benefits from ns precision on a pin.
- Dokk resolution: normalize ns→s in `dokk-owui` pins resource; FFI record
  names unit-explicit (R5). Status: `upstream-candidate` (pending 1.2 lane
  implementation).

## UC-2 — Unknown/inaccessible chat GET/POST returns 401, not 404

- Evidence: `vendor/open_webui/backend/open_webui/routers/chats.py:1645`
  (GET), `:1718-1722` (POST); DELETE genuinely 404s (`:1997-2001`).
- Why it's odd: 401 implies "re-authenticate" for a resource that simply
  doesn't exist; clients cannot distinguish expired session from deleted
  chat by status alone.
- Dokk resolution: `DokkError` mapping (Phase 0.4) must not infer NotFound
  from status code alone on these routes; UI shows "chat unavailable",
  never a re-login prompt, for 401-on-chat. Status: `upstream-candidate`.

## UC-3 — Chat pin is a toggle-only route

- Evidence: `vendor/open_webui/backend/open_webui/routers/chats.py:2046-2066`
  (`POST /{id}/pin` toggles; no unpin route).
- Why it's odd: non-idempotent toggle makes retries and multi-device races
  flip state; no way to express desired end-state.
- Dokk resolution: UI sends toggle only after reading current pinned state;
  optimistic updates reconcile from server truth. Status:
  `upstream-candidate` (idempotent pin/unpin).

## UC-4 — Chat list `sort_by` silently ignores unknown values

- Evidence: `vendor/open_webui/backend/open_webui/models/chats.py:168-175`
  (falls back to `updated_at`; no 422). Shared-folder board DOES 422 in
  workspace mode (`routers/folders.py:745-746`) — inconsistent.
- Dokk resolution: client-side enum of vendor-verified sort keys; never
  send unvalidated strings. Status: `upstream-candidate`.

## UC-5 — `snippet` is always null in list/pinned queries

- Evidence: `vendor/open_webui/backend/open_webui/models/chats.py:1783-1793`,
  `:2275-2283` (never populated by these queries).
- Why it's odd: a advertised response field that is structurally dead.
- Dokk resolution: treat as absent (rule 4); do not render snippet from
  list rows. Status: `normalized`.

## UC-6 — DELETE bodies are bare booleans

- Evidence: `vendor/open_webui/backend/open_webui/routers/chats.py:1976`
  (`response_model=bool`), `routers/folders.py:1275` (`return True`).
- Why it's odd: elsewhere OWUI wraps responses in objects; an observed
  `{"response": true}` shape must not be assumed.
- Dokk resolution: wire tests assert bare bool (R4). Status: `normalized`.

> Mining provenance: head-start J1 drafts (2026-12-23), citations
> machine-verified 302/302 file:line. Slices land in `docs/api/domains/`
> at Phase 0.6 with content-anchor re-verification.