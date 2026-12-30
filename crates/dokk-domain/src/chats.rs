//! Chat history as a DAG (contract rule 1) and the thread flattener.
//! Message `timestamp` and chat `created_at`/`updated_at`: Unix **seconds**;
//! nested `chat.timestamp`: **milliseconds**. Convert explicitly at boundaries.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::error::DokkClientError;

/// One node of the chat history DAG, exactly as it appears on the wire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawMessage {
    /// UUID of this message.
    pub id: String,
    /// Parent node (`parentId` on the wire); `None` marks a root.
    #[serde(rename = "parentId", default)]
    pub parent_id: Option<String>,
    /// Child nodes (`childrenIds` on the wire); may be empty for leaves.
    #[serde(rename = "childrenIds", default)]
    pub children_ids: Vec<String>,
    /// Wire role string; unknown future roles decode instead of failing.
    pub role: String,
    /// Full message text (not the delta).
    pub content: String,
    /// Unix **seconds** — never milliseconds (rule 1).
    #[serde(default)]
    pub timestamp: i64,
    /// Model id for assistant messages.
    #[serde(default)]
    pub model: Option<String>,
    /// Server-side completion flag (undocumented shape — do not rely).
    #[serde(default)]
    pub done: Option<bool>,
}

/// `chat.history`: the branch pointer plus the UUID-keyed message map.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct History {
    /// Active branch tip (`currentId`); null on empty chats.
    #[serde(rename = "currentId")]
    pub current_id: Option<String>,
    /// All messages in the DAG, keyed by UUID.
    #[serde(rename = "messages")]
    pub messages: HashMap<String, RawMessage>,
}

/// The `chat` sub-object of a stored chat document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatBody {
    /// Chat title override.
    #[serde(default)]
    pub title: Option<String>,
    /// Per-chat generation params (shape varies by model — opaque here).
    #[serde(default)]
    pub params: Option<serde_json::Value>,
    /// The DAG.
    pub history: History,
    /// Nested `chat.timestamp` — Unix **milliseconds** (frontend `Date.now()`).
    #[serde(default)]
    pub timestamp: Option<i64>,
}

/// Stored chat document — vendor `ChatResponse` / `ChatAccessResponse` fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatDoc {
    /// Chat UUID.
    pub id: String,
    /// Owning user id.
    #[serde(default)]
    pub user_id: Option<String>,
    /// Top-level title.
    #[serde(default)]
    pub title: Option<String>,
    /// The payload: history, params, etc.
    #[serde(default)]
    pub chat: Option<ChatBody>,
    /// Unix **seconds** (vendor `Chat.updated_at = int(time.time())`).
    #[serde(default)]
    pub updated_at: i64,
    /// Unix **seconds** (vendor `Chat.created_at = int(time.time())`).
    #[serde(default)]
    pub created_at: i64,
}

impl ChatDoc {
    /// The history DAG, if the document carries one.
    #[must_use]
    pub fn history(&self) -> Option<&History> {
        self.chat.as_ref().map(|c| &c.history)
    }
}

/// Flatten the active branch of a [`History`] into a root-first list
/// (`current_id → parent_id → … → root`, reversed).
///
/// Edge cases (each unit-tested): `None` pointer or missing node → empty vec;
/// missing parent mid-path → partial path; orphans excluded.
///
/// # Errors
///
/// [`DokkClientError::HistoryCycle`] when the parent chain revisits a node (the
/// visited set guarantees termination).
pub fn flatten_thread(history: &History) -> Result<Vec<RawMessage>, DokkClientError> {
    let mut path: Vec<RawMessage> = Vec::new();
    let mut visited: HashSet<String> = HashSet::new();
    let mut cursor = history.current_id.clone();
    while let Some(id) = cursor {
        if !visited.insert(id.clone()) {
            return Err(DokkClientError::HistoryCycle(id));
        }
        let Some(entry) = history.messages.get(&id) else {
            break; // missing node: stop with what we have (documented above)
        };
        path.push(entry.clone());
        // cursor was moved by the `while let` pattern; a fresh assignment is
        // the correct form here, so the clone-assign lint does not apply.
        #[allow(clippy::assigning_clones)]
        {
            cursor = entry.parent_id.clone();
        }
    }
    path.reverse();
    Ok(path)
}

/// Ids of the active branch, root-first (same walk as [`flatten_thread`]).
/// Cycles truncate at the first repeated node instead of erroring.
#[must_use]
pub fn active_branch_ids(history: &History) -> Vec<String> {
    let mut ids = Vec::new();
    let mut visited: HashSet<&str> = HashSet::new();
    let mut cursor = history.current_id.as_deref();
    while let Some(id) = cursor {
        if !visited.insert(id) {
            break;
        }
        // Missing node: stop with what we have (mirrors `flatten_thread`).
        let Some(msg) = history.messages.get(id) else {
            break;
        };
        ids.push(id.to_string());
        cursor = msg.parent_id.as_deref();
    }
    ids.reverse();
    ids
}

/// Direct children of `id` present in the map (the wire list may reference
/// pruned nodes).
#[must_use]
pub fn children_of<'a>(history: &'a History, id: &str) -> Vec<&'a RawMessage> {
    history
        .messages
        .get(id)
        .map(|m| {
            m.children_ids
                .iter()
                .filter_map(|cid| history.messages.get(cid))
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
