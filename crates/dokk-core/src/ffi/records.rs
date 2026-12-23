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
