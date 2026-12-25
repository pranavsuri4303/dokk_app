//! Flat, Swift-friendly records (invariant R5).
//!
//! One `Dokk<Name>` per concept — the naming registry lives in
//! `docs/agents/_records.md`. Timestamp fields are unit-explicit: message
//! timestamps are Unix **seconds**, chat-level timestamps are Unix
//! **milliseconds** (rule 1); wire-unit conversion happens in the domain
//! mappers, never by magnitude guess.

/// A model row for `SwiftUI` pickers.
#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct DokkModel {
    /// Model id (wire `id`).
    pub id: String,
    /// Display name (wire `name`, falling back to `id`).
    pub name: String,
}

/// A chat list row.
#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct DokkChat {
    /// Chat uuid.
    pub id: String,
    /// Chat title (`"Untitled"` when empty).
    pub title: String,
    /// Unix **milliseconds** (chat-level timestamps are ms — rule 1).
    pub updated_at_unix_ms: i64,
}

/// One flattened message on the active branch, root-first.
#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct DokkMessage {
    /// Message uuid.
    pub id: String,
    /// `"user"` / `"assistant"` / `"system"`.
    pub role: String,
    /// Full message text.
    pub content: String,
    /// Unix **seconds** (message-level timestamps are seconds — rule 1).
    pub timestamp_unix_s: i64,
    /// Model that produced an assistant message, when known.
    pub model: Option<String>,
}

/// A folder row for sidebar tree rendering.
///
/// Both the flat list (`GET /api/v1/folders/`) and CRUD responses share this
/// shape; `created_at`/`updated_at` are Unix **seconds**
/// (`models/folders.py:122-123`).
#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct DokkFolder {
    /// Folder uuid.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Parent folder uuid; `None` = root.
    pub parent_id: Option<String>,
    /// Whether the sidebar node is expanded.
    pub is_expanded: bool,
    /// Unix **seconds**.
    pub created_at_unix_s: i64,
    /// Unix **seconds**.
    pub updated_at_unix_s: i64,
}

/// A pin row (`GET /api/v1/pins/`).
///
/// Wire `created_at` is epoch **nanoseconds** (`models/pins.py:33,60`,
/// `time.time_ns()`); normalized to seconds at the FFI boundary.
#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct DokkPin {
    /// Vendor Literal: `folder|note|canvas|artifact`.
    pub resource_type: String,
    /// Target row uuid.
    pub resource_id: String,
    /// Display title from the target row.
    pub title: String,
    /// Folder icon emoji; `None` for non-folder pins.
    pub icon: Option<String>,
    /// Wire nanoseconds divided by `1_000_000_000` → Unix **seconds**.
    pub created_at_unix_s: i64,
}

/// A knowledge-base row (`GET /api/v1/knowledge/`).
#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct DokkKnowledge {
    /// Knowledge-base uuid.
    pub id: String,
    /// Human-readable name.
    pub name: String,
    /// Optional description text.
    pub description: Option<String>,
}
