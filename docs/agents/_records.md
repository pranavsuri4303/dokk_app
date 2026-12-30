# Record naming registry (`Dokk<Name>`) — Phase 0.4

One `Dokk<Name>` per concept across the whole FFI surface (invariant R5).
Lanes **claim names here before** adding records to `crates/dokk-core/src/ffi/`;
collisions are resolved by the integrator, never by renaming in-lane.
The Dokk-native agentic names are pre-declared below; other new names are
proposed in the owning `docs/agents/<domain>.md` card and get integrator
sign-off at merge.

Rules for every record:

- **Flat only.** No `HashMap`, no generics, no async traits, no `dokk-client`
  wire types in FFI signatures. Wire shapes are fully resolved in `dokk-client`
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
| `DokkWorkspaceFileEntry` | record | `ffi/workspace_files.rs` | Directory entry: `name`, `path`, `kind`, `hidden`, optional `size`. |
| `DokkWorkspaceFileListing` | record | `ffi/workspace_files.rs` | One-level listing: `path`, `entries`, `truncated`, `incomplete`. |
| `DokkWorkspaceFileStat` | record | `ffi/workspace_files.rs` | File/directory metadata: `path`, `absolute_path`, `kind`, optional `bytes`, `version`. |
| `DokkWorkspaceFileText` | record | `ffi/workspace_files.rs` | Paged text window: `path`, `absolute_path`, `kind`, `bytes`, `version`, `offset`, `lines`, `text`, `eof`. |
| `DokkWorkspaceFileBytes` | record | `ffi/workspace_files.rs` | Raw byte window; `Vec<u8>` → Swift `Data`. |
| `DokkWorkspaceFileSearchMatch` | record | `ffi/workspace_files.rs` | Search match: `path`, `name`, `kind`. |
| `DokkWorkspaceFileSearchResult` | record | `ffi/workspace_files.rs` | Bounded search result: `matches`, `truncated`, `incomplete`. |
| `DokkSessionEvent` | record | `ffi/sessions.rs` | Durable session-log row: `id`, `session_id`, `seq`, `kind`, `payload_json` (opaque payload serialized as a JSON string), `created_at` (ISO 8601 UTC string, wire format preserved — not an epoch; see below). |
| `DokkSessionEventsPage` | record | `ffi/sessions.rs` | One cursor page: `events` (ascending `seq`), `next_seq` (last returned seq, supplied cursor on an empty page, or `None` when no events exist yet). |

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
| `DokkLoginPrompt` | record | Lane 1.4 (auths) | What `login()` surfaces to the UI: approval URL + flow state. PKCE primitives stay in `dokk-client::auth`. |
| `DokkSessionStore` | callback interface | Lane 1.4 (auths) | Swift-Keychain-backed persistence seam (load/save/clear of one versioned JSON blob); Rust owns refresh/single-flight. |

## Pre-declared Dokk-native agentic records (DSH port — names reserved; fields finalized by the lane)

| Name | Kind | Owning lane | Concept / unit notes |
|---|---|---|---|
| `DokkMcpServer` | record | `mcp` domain (Wave 2) | Managed MCP server row: id, name, transport (`stdio` or streamable-HTTP), command/args or URL, enabled, status. No secrets (R9): env/header values never ride in records. Timestamps `_unix_ms`. |
| `DokkMcpTool` | record | `mcp` domain (Wave 2) | One discovered tool: server id, tool name, namespaced `mcp__<server>__<tool>`, description, flat JSON-string input schema (no nested maps/generics across FFI). |
| `DokkWorkspace` | record | `workspaces` domain (Wave 2) | Workspace project row: id, name, timestamps `_unix_ms`. |
| `DokkWorkspaceFolder` | record | `workspaces` domain (Wave 2) | Ordered directory entry in a workspace environment: workspace id, path, sort index, `is_primary`. |
| `DokkSessionSearchMatch` | record | `search` domain (Wave 2) | One session-search hit: session id, message id, snippet, score. Hit timestamp is unit-explicit: message rows carry `timestamp_unix_s` (DAG message unit), title-only hits carry session `updated_at_unix_ms` — never a bare `timestamp`. |
| `DokkApproval` | record | `approvals` domain (Wave 1) | Durable pending approval: id, session id, exact-call identity (server/tool + call digest), state token, status, `requested_at_unix_ms`, optional `decided_at_unix_ms`. Single-use; tokens never logged (R9). |
| `DokkAuxModelTask` | record | `aux-models` domain (Wave 2) | Per-task route: task kind (title / compaction / translation), model id, reasoning effort, `updated_at_unix_ms`. |
| `DokkGitRemote` | record | `forge` lane (Mac-local `crates/dokk-local/src/git/`, Wave 3) | Git remote row: name, fetch/push URL (credentials stripped — R9), upstream branch, ahead/behind commit counts (counts, not time). |
| `DokkGitBranch` | record | `forge` lane (Mac-local `crates/dokk-local/src/git/`, Wave 3) | Branch row: name, `is_current`, upstream remote/branch, ahead/behind commit counts, head commit id; no timestamps. |
| `DokkGitWorktree` | record | `forge` lane (Mac-local `crates/dokk-local/src/git/`, Wave 3) | Worktree row: path, branch name, `is_main`, head commit id, `created_at_unix_ms`. |

## Timestamp unit ground truth (vendor `dd63cdd5`, v0.14.3)

| Wire value | Unit | Evidence | FFI convention |
|---|---|---|---|
| Chat list row `updated_at` / `created_at` | seconds | `models/chats.py` uses `int(time.time())` | `DokkChat.updated_at_unix_ms` (mapper converts s→ms) |
| Nested chat blob `chat.timestamp` | **milliseconds** | frontend chat document (rule 1) | `_unix_ms` |
| Message `timestamp` | seconds | rule 1; DAG message rows | `DokkMessage.timestamp_unix_s` |
| Pin `created_at` | **nanoseconds** | `models/pins.py:33` ("epoch nanoseconds"), `:60` (`time.time_ns()`) | `dokk-client` normalizes ns→s; `created_at_unix_s` |
| Session `expires_at` / `refresh_expires_at` | explicit units stored | `SessionTokens` (`expires_at_unix_ms`, audit A4) | `_unix_ms` |
| Session event `createdAt` | ISO 8601 UTC string | contract slice `docs/api/domains/sessions.json` (`SessionEventView.createdAt`, `date-time`) | `DokkSessionEvent.created_at` (ISO string preserved, not an epoch) |

Conversion is always explicit at one layer (`dokk-client` normalization or the FFI
mapper) — never by magnitude heuristic (audit A4).
