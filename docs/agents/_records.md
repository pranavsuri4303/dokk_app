# Record naming registry (`Dokk<Name>`) — Phase 0.4

One `Dokk<Name>` per concept across the whole FFI surface (invariant R5).
Lanes **claim names here before** adding records to `crates/dokk-core/src/ffi/`;
collisions are resolved by the integrator, never by renaming in-lane.
Wave-2 names are not pre-declared: propose `Dokk<Concept>` in the lane's
`docs/agents/<domain>.md` and get integrator sign-off at merge.

Rules for every record:

- **Flat only.** No `HashMap`, no generics, no async traits, no `dokk-owui`
  wire types in FFI signatures. Wire shapes are fully resolved in `dokk-owui`
  (DAG flattening, unit normalization) before anything crosses UniFFI.
- **Unit-explicit timestamps.** Every time field names its unit:
  `_unix_s` (seconds) or `_unix_ms` (milliseconds). Never a bare `timestamp`.
- **No secrets.** Tokens/keys never ride in records (R9); session material
  crosses only via the Lane 1.4 session-store seam (versioned JSON blob /
  callback), stored by Swift in the Keychain.

## Implemented records (do not rename; extend additively)

| Name | Kind | File | Notes |
|---|---|---|---|
| `DokkModel` | record | `ffi/records.rs` | Picker row: `id`, `name`. Lane 1.3 extends the domain, not this row. |
| `DokkChat` | record | `ffi/records.rs` | Chat **list row**: `id`, `title`, `updated_at_unix_ms`. Wire `updated_at` is seconds; the mapper converts s→ms explicitly. |
| `DokkMessage` | record | `ffi/records.rs` | Flattened active-branch message: `timestamp_unix_s` (wire seconds), `role`/`content`/`model`. |
| `DokkError` | error enum | `ffi/error.rs` | Includes pre-declared `NotFound` / `Conflict` / `Permission` / `Unimplemented{hint}`; mapping rules are vendor-cited in that file. |
| `DokkController` | object | `ffi/controller.rs` | The service object; one exported impl block per domain file. |
| `DokkFolder` | record | `ffi/records.rs` | Sidebar folder node: `id`, `name`, `parent_id`, `is_expanded`, `created_at_unix_s`, `updated_at_unix_s`. Timestamps are wire seconds (`models/folders.py:122-123`). |
| `DokkPin` | record | `ffi/records.rs` | Pin row: `resource_type`, `resource_id`, `title`, `icon`, `created_at_unix_s`. Wire ns → s in `map_pin` (`/ 1_000_000_000`). |
| `DokkKnowledge` | record | `ffi/records.rs` | Knowledge-base row: `id`, `name`, `description`. |

Rust-side helpers (`AuthReaction`, `classify_auth_detail`, `DETAIL_*`) are
**not** FFI types and do not need registry entries.

## Pre-declared spine records (names reserved; fields finalized by the lane)

| Name | Kind | Owning lane | Concept / unit notes |
|---|---|---|---|
| `DokkChatDetail` | record | Lane 1.2 (chats) | Full chat document for the conversation view. Nested frontend `chat.timestamp` is **ms** (`_unix_ms`); `ChatDoc` `created_at`/`updated_at` columns are **seconds** on the wire — normalize explicitly, never guess. |
| `DokkModelDetail` | record | Lane 1.3 (models) | `GET /models/{id}` metadata surface; flat projection of the vendor-verified fields only. |
| `DokkStreamEvent` | record/flat enum | Lane 1.4 (completions/realtime), shaped by Lane 1.1 | One event concept for streaming: delta / reasoning delta / snapshot / tool item / source / status / done / error / title. Carries the vendor `sequence` for gap→resync. No wire envelope types cross. |
| `DokkEventListener` | callback interface | Lane 1.4 | Sync `on_event(event: DokkStreamEvent)` (UniFFI 0.33 callbacks are `Sendable`, arrive off-main; never call back while holding a Rust lock). |
| `DokkSubscription` | object | Lane 1.4 | Subscribe handle with idempotent, non-blocking `cancel()`. |
| `DokkSession` | record | Lane 1.4 (auths) | Session **metadata** (session id, `expires_at_unix_ms`, `refresh_expires_at_unix_ms`, display identity) — never access/refresh tokens. |
| `DokkLoginPrompt` | record | Lane 1.4 (auths) | What `login()` surfaces to the UI: approval URL + flow state. PKCE primitives stay in `dokk-owui::auth`. |
| `DokkSessionStore` | callback interface | Lane 1.4 (auths) | Swift-Keychain-backed persistence seam (load/save/clear of one versioned JSON blob); Rust owns refresh/single-flight. |

## Timestamp unit ground truth (vendor `dd63cdd5`, v0.14.3)

| Wire value | Unit | Evidence | FFI convention |
|---|---|---|---|
| Chat list row `updated_at` / `created_at` | seconds | `models/chats.py` uses `int(time.time())` | `DokkChat.updated_at_unix_ms` (mapper converts s→ms) |
| Nested chat blob `chat.timestamp` | **milliseconds** | frontend chat document (rule 1) | `_unix_ms` |
| Message `timestamp` | seconds | rule 1; DAG message rows | `DokkMessage.timestamp_unix_s` |
| Pin `created_at` | **nanoseconds** | `models/pins.py:33` ("epoch nanoseconds"), `:60` (`time.time_ns()`) | owui normalizes ns→s; `created_at_unix_s` |
| Session `expires_at` / `refresh_expires_at` | explicit units stored | `SessionTokens` (`expires_at_unix_ms`, audit A4) | `_unix_ms` |

Conversion is always explicit at one layer (owui normalization or the FFI
mapper) — never by magnitude heuristic (audit A4).
