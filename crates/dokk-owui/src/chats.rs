//! Chat history as a DAG (contract rule 1) and the thread flattener.
//!
//! `Open WebUI` does **not** store a chat as a list. `GET /api/v1/chats/{id}`
//! returns `chat.history.messages` as a UUID-keyed map where every message
//! carries `parentId` / `childrenIds`, and the branch the UI shows is pinned
//! by the camelCase pointer `history.currentId`. Timestamp units differ and
//! mixing them up is a blocking review finding:
//!
//! - `RawMessage.timestamp` (and vendor chat `updated_at` / `created_at`) —
//!   Unix **seconds**
//! - nested frontend `chat.timestamp` — Unix **milliseconds**
//!
//! Message `timestamp` is Unix **seconds** (rule 1). Chat list/db timestamps
//! (`updated_at` / `created_at` on vendor `ChatTitleIdResponse` and
//! `ChatResponse`) are Unix **seconds** too (`int(time.time())`); the nested
//! frontend `chat.timestamp` is milliseconds. Convert explicitly at the
//! boundary — never by magnitude heuristics.
//!
//! Flattening (`currentId → root`) happens **inside this crate**, before any
//! type crosses `UniFFI`: `dokk-core` only ever sees a `Vec` in root-first order.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::error::OwuiError;

/// One node of the chat history DAG, exactly as it appears on the wire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawMessage {
    /// UUID of this message.
    pub id: String,
    /// Parent node (`parentId` on the wire); `None` marks a root.
    #[serde(rename = "parentId", default)]
    pub parent_id: Option<String>,
    /// Child nodes (`childrenIds` on the wire). May be empty for leaves.
    #[serde(rename = "childrenIds", default)]
    pub children_ids: Vec<String>,
    /// `"user"`, `"assistant"`, or `"system"` (wire values; kept as `String`
    /// so unknown future roles decode instead of failing).
    pub role: String,
    /// Full message text (not the delta).
    pub content: String,
    /// Unix **seconds** — never milliseconds (rule 1).
    #[serde(default)]
    pub timestamp: i64,
    /// Model id for assistant messages; absent for user messages.
    #[serde(default)]
    pub model: Option<String>,
    /// Server-side completion flag (undocumented shape — do not rely).
    #[serde(default)]
    pub done: Option<bool>,
}

/// `chat.history`: the branch pointer plus the UUID-keyed message map.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct History {
    /// Active branch tip (`currentId` on the wire). May be null on empty chats.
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

/// A full stored chat document from `GET /api/v1/chats/{id}` — vendor
/// `ChatResponse` / `ChatAccessResponse` fields.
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

/// Flatten the active branch of a [`History`] into a root-first list.
///
/// Walks `current_id → parent_id → … → root`, then reverses.
///
/// Documented edge-case behavior (each case has a unit test):
/// - `current_id == None` (empty chat) → `Ok(vec![])`.
/// - `current_id` names a node missing from `messages` → `Ok(vec![])`
///   (the walk cannot start; treated as "stop with what you have").
/// - A `parentId` names a missing node mid-path → walk stops and the partial
///   path is returned (tolerant to server-side pruning).
/// - `parentId` cycle → `Err(OwuiError::HistoryCycle)` naming the repeated
///   node; the visited set guarantees termination.
/// - Orphan nodes not on the active path are excluded entirely.
///
/// # Errors
///
/// [`OwuiError::HistoryCycle`] when the parent chain revisits a node.
pub fn flatten_thread(history: &History) -> Result<Vec<RawMessage>, OwuiError> {
    let mut path: Vec<RawMessage> = Vec::new();
    let mut visited: HashSet<String> = HashSet::new();
    let mut cursor = history.current_id.clone();
    while let Some(id) = cursor {
        if !visited.insert(id.clone()) {
            return Err(OwuiError::HistoryCycle(id));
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
///
/// On a cyclic DAG this truncates at the first repeated node rather than
/// erroring — prefer [`flatten_thread`] when validity matters.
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

/// Direct children of `id` that exist in the map (`children_of` is filtered —
/// the wire list may reference pruned nodes).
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
mod tests {
    use super::*;
    use serde_json::{json, Value};

    /// Build a history from JSON so every serde rename (`parentId`,
    /// `childrenIds`, `currentId`) is exercised by the fixtures themselves.
    fn history_from(v: serde_json::Value) -> History {
        serde_json::from_value(v).expect("fixture must match the wire shape")
    }

    fn msg(
        id: &str,
        parent: Option<&str>,
        children: &[&str],
        ts: i64,
        role: &str,
    ) -> serde_json::Value {
        json!({
            "id": id,
            "parentId": parent,
            "childrenIds": children,
            "role": role,
            "content": format!("{role} text of {id}"),
            "timestamp": ts,
            "model": if role == "assistant" { json!("qwen3.8-flash") } else { Value::Null },
            "done": true,
        })
    }

    #[test]
    fn wire_renames_are_exercised() {
        let h = history_from(json!({
            "currentId": "m1",
            "messages": {
                "m1": { "id": "m1", "parentId": null, "childrenIds": [],
                        "role": "user", "content": "hi", "timestamp": 1_717_171_717 }
            }
        }));
        assert_eq!(h.current_id.as_deref(), Some("m1"));
        let m = &h.messages["m1"];
        assert_eq!(m.parent_id, None);
        assert_eq!(m.timestamp, 1_717_171_717); // seconds preserved exactly
        assert!(m.model.is_none());
        assert_eq!(m.done, None);
    }

    #[test]
    fn flatten_empty_history_none_pointer() {
        let h = History::default();
        assert_eq!(flatten_thread(&h).unwrap(), Vec::new());
    }

    #[test]
    fn flatten_empty_messages_with_current_id_null() {
        let h = history_from(json!({ "currentId": null, "messages": {} }));
        assert_eq!(flatten_thread(&h).unwrap(), Vec::new());
        assert_eq!(active_branch_ids(&h), Vec::<String>::new());
    }

    #[test]
    fn flatten_single_root_message() {
        let h = history_from(json!({
            "currentId": "root",
            "messages": { "root": msg("root", None, &[], 1_700_000_000, "user") }
        }));
        let flat = flatten_thread(&h).unwrap();
        assert_eq!(flat.len(), 1);
        assert_eq!(flat[0].id, "root");
        assert_eq!(flat[0].timestamp, 1_700_000_000);
    }

    #[test]
    fn flatten_linear_chain_of_five_in_root_first_order() {
        let h = history_from(json!({
            "currentId": "m5",
            "messages": {
                "m1": msg("m1", None, &["m2"], 100, "user"),
                "m2": msg("m2", Some("m1"), &["m3"], 101, "assistant"),
                "m3": msg("m3", Some("m2"), &["m4"], 102, "user"),
                "m4": msg("m4", Some("m3"), &["m5"], 103, "assistant"),
                "m5": msg("m5", Some("m4"), &[], 104, "assistant"),
            }
        }));
        let flat = flatten_thread(&h).unwrap();
        let ids: Vec<&str> = flat.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, vec!["m1", "m2", "m3", "m4", "m5"]);
    }

    #[test]
    fn flatten_branching_current_on_second_branch_only() {
        // root → a1 → a2  (old branch)
        // root → b1 → b2 → b3  (active branch, currentId at b3)
        let h = history_from(json!({
            "currentId": "b3",
            "messages": {
                "root": msg("root", None, &["a1", "b1"], 10, "user"),
                "a1": msg("a1", Some("root"), &["a2"], 11, "assistant"),
                "a2": msg("a2", Some("a1"), &[], 12, "user"),
                "b1": msg("b1", Some("root"), &["b2"], 13, "assistant"),
                "b2": msg("b2", Some("b1"), &["b3"], 14, "user"),
                "b3": msg("b3", Some("b2"), &[], 15, "assistant"),
            }
        }));
        let flat = flatten_thread(&h).unwrap();
        let ids: Vec<&str> = flat.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["root", "b1", "b2", "b3"],
            "only the active branch"
        );
        // a-branch and siblings excluded
        assert!(!flat.iter().any(|m| m.id.starts_with('a')));
        assert_eq!(active_branch_ids(&h), vec!["root", "b1", "b2", "b3"]);
    }

    #[test]
    fn flatten_mid_branch_current_id_stops_at_pointer() {
        let h = history_from(json!({
            "currentId": "b2", // tip is not a leaf
            "messages": {
                "root": msg("root", None, &["b1"], 1, "user"),
                "b1": msg("b1", Some("root"), &["b2"], 2, "assistant"),
                "b2": msg("b2", Some("b1"), &["b3"], 3, "user"),
                "b3": msg("b3", Some("b2"), &[], 4, "assistant"),
            }
        }));
        let ids: Vec<String> = flatten_thread(&h)
            .unwrap()
            .into_iter()
            .map(|m| m.id)
            .collect();
        assert_eq!(ids, vec!["root", "b1", "b2"]);
    }

    #[test]
    fn flatten_current_id_references_missing_node() {
        let h = history_from(json!({
            "currentId": "ghost",
            "messages": { "root": msg("root", None, &[], 1, "user") }
        }));
        // Documented: the walk cannot start → empty thread, not an error.
        assert_eq!(flatten_thread(&h).unwrap(), Vec::new());
        assert_eq!(active_branch_ids(&h), Vec::<String>::new());
    }

    #[test]
    fn flatten_missing_parent_mid_path_stops_with_partial() {
        let h = history_from(json!({
            "currentId": "m3",
            "messages": {
                "m1": msg("m1", None, &["m2"], 1, "user"),
                "m2": msg("m2", Some("m1"), &["m3"], 2, "assistant"),
                // m2's parent m0 was pruned server-side
                "m3": msg("m3", Some("m4"), &[], 3, "user"),
            }
        }));
        // m3 → m4 (missing) stops; we get m3 only.
        let ids: Vec<String> = flatten_thread(&h)
            .unwrap()
            .into_iter()
            .map(|m| m.id)
            .collect();
        assert_eq!(ids, vec!["m3"]);
    }

    #[test]
    fn flatten_parent_id_cycle_errors_and_terminates() {
        // a → b → c → a (cycle). currentId = c.
        let h = history_from(json!({
            "currentId": "c",
            "messages": {
                "a": msg("a", Some("c"), &["b"], 1, "user"),
                "b": msg("b", Some("a"), &["c"], 2, "assistant"),
                "c": msg("c", Some("b"), &[], 3, "user"),
            }
        }));
        let err = flatten_thread(&h).unwrap_err();
        // Walk starts at c: c → b → a → c (already visited) — c repeats.
        assert!(matches!(&err, OwuiError::HistoryCycle(id) if id == "c"));
        // active_branch_ids truncates instead of erroring (documented),
        // root-first: walk c → b → a, then a's parent `c` is already visited.
        assert_eq!(active_branch_ids(&h), vec!["a", "b", "c"]);
    }

    #[test]
    fn flatten_self_parent_cycle() {
        let h = history_from(json!({
            "currentId": "s",
            "messages": { "s": msg("s", Some("s"), &[], 1, "user") }
        }));
        let err = flatten_thread(&h).unwrap_err();
        assert!(matches!(err, OwuiError::HistoryCycle(_)));
    }

    #[test]
    fn flatten_excludes_orphan_nodes() {
        let h = history_from(json!({
            "currentId": "x2",
            "messages": {
                "x1": msg("x1", None, &["x2"], 1, "user"),
                "x2": msg("x2", Some("x1"), &[], 2, "assistant"),
                "orphan": msg("orphan", Some("nowhere"), &[], 3, "user"),
                "nowhere_missing": json!({ "id": "nowhere_missing", "parentId": null,
                    "childrenIds": [], "role": "system", "content": "sys", "timestamp": 4 }),
            }
        }));
        let ids: Vec<String> = flatten_thread(&h)
            .unwrap()
            .into_iter()
            .map(|m| m.id)
            .collect();
        assert_eq!(ids, vec!["x1", "x2"]);
    }

    #[test]
    fn timestamps_preserved_exactly_as_seconds() {
        let ts = 1_735_123_456_i64; // plausible 2024 unix-seconds
        let h = history_from(json!({
            "currentId": "t",
            "messages": { "t": msg("t", None, &[], ts, "assistant") }
        }));
        let flat = flatten_thread(&h).unwrap();
        assert_eq!(flat[0].timestamp, ts, "no unit conversion may occur");
        assert_eq!(flat[0].model.as_deref(), Some("qwen3.8-flash"));
        assert_eq!(flat[0].done, Some(true));
    }

    #[test]
    fn chat_doc_full_shape_uses_vendor_chat_response_fields() {
        let doc: ChatDoc = serde_json::from_value(json!({
            "id": "chat-1",
            "user_id": "u-1",
            "title": "Demo",
            "created_at": 1_717_000_000_i64, // seconds
            "updated_at": 1_717_000_001_i64, // seconds
            "chat": {
                "title": "Demo",
                "params": { "temperature": 0.7 },
                "history": {
                    "currentId": "r",
                    "messages": { "r": msg("r", None, &[], 5, "user") }
                },
                "timestamp": 1_717_000_000_123_i64 // nested chat ms
            }
        }))
        .unwrap();
        assert_eq!(doc.id, "chat-1");
        assert_eq!(doc.user_id.as_deref(), Some("u-1"));
        assert_eq!(doc.created_at, 1_717_000_000);
        assert_eq!(doc.updated_at, 1_717_000_001);
        assert_eq!(
            doc.chat.as_ref().unwrap().timestamp,
            Some(1_717_000_000_123)
        );
        let flat = flatten_thread(doc.history().unwrap()).unwrap();
        assert_eq!(flat.len(), 1);
        assert_eq!(
            doc.chat.as_ref().unwrap().params.as_ref().unwrap()["temperature"].as_f64(),
            Some(0.7)
        );
    }

    #[test]
    fn chat_doc_without_chat_body_decodes() {
        let doc: ChatDoc = serde_json::from_value(json!({ "id": "c" })).unwrap();
        assert!(doc.history().is_none());
    }

    #[test]
    fn children_of_filters_missing_and_lists_branches() {
        let h = history_from(json!({
            "currentId": "b1",
            "messages": {
                "root": msg("root", None, &["a1", "ghost", "b1"], 1, "user"),
                "a1": msg("a1", Some("root"), &[], 2, "assistant"),
                "b1": msg("b1", Some("root"), &[], 3, "assistant"),
            }
        }));
        let kids = children_of(&h, "root");
        let kid_ids: Vec<&str> = kids.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(kid_ids, vec!["a1", "b1"]); // "ghost" pruned
        assert_eq!(children_of(&h, "nope"), Vec::<&RawMessage>::new());
    }
}
