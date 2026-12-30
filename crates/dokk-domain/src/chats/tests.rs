//! DAG flatten unit tests (rule 1): branching, mid-branch pointers, cycles,
//! orphans, timestamp units. Moved from dokk-client; names/assertions intact.

use super::*;
use crate::error::DokkClientError;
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
    assert!(matches!(&err, DokkClientError::HistoryCycle(id) if id == "c"));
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
    assert!(matches!(err, DokkClientError::HistoryCycle(_)));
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
