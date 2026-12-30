//! Envelope decoding tests.

use super::*;

#[test]
fn decodes_text_and_reasoning_deltas() {
    let mut tracker = SequenceTracker::default();
    let events = decode_envelope(&delta(DELTA_OUTPUT_TEXT, 1), &mut tracker);
    assert_eq!(
        events,
        vec![RealtimeEvent::Delta {
            chat_id: "chat-1".into(),
            message_id: "msg-1".into(),
            delta: "He".into(),
            sequence: Some(1),
        }]
    );
    let reasoning = envelope(
        KIND_RESPONSE_COMPLETION,
        json!({
            "type": DELTA_REASONING_TEXT,
            "item_id": "item-r",
            "output_index": 0,
            "content_index": 0,
            "delta": "thinking",
            "sequence": 2,
        }),
    );
    assert_eq!(
        decode_envelope(&reasoning, &mut tracker),
        vec![RealtimeEvent::ReasoningDelta {
            chat_id: "chat-1".into(),
            message_id: "msg-1".into(),
            delta: "thinking".into(),
            sequence: Some(2),
        }]
    );
}

#[test]
fn decodes_tool_argument_deltas() {
    let mut tracker = SequenceTracker::default();
    let env = envelope(
        KIND_RESPONSE_COMPLETION,
        json!({
            "type": DELTA_FUNCTION_CALL_ARGUMENTS,
            "item_id": "call-1",
            "output_index": 1,
            "delta": "{\"q\":",
            "sequence": 1,
        }),
    );
    assert_eq!(
        decode_envelope(&env, &mut tracker),
        vec![RealtimeEvent::ToolArgsDelta {
            chat_id: "chat-1".into(),
            message_id: "msg-1".into(),
            item_id: "call-1".into(),
            delta: "{\"q\":".into(),
            sequence: Some(1),
        }]
    );
}

#[test]
fn decodes_output_items_added_and_done() {
    let mut tracker = SequenceTracker::default();
    let item = json!({
        "type": "function_call",
        "id": "call-1",
        "call_id": "call-1",
        "name": "search",
        "arguments": "{}",
        "status": "in_progress",
    });
    for (kind, completed) in [(ITEM_ADDED, false), (ITEM_DONE, true)] {
        let sequence = i64::from(completed) + 1;
        let env = envelope(
            KIND_RESPONSE_COMPLETION,
            json!({
                "type": kind,
                "output_index": 0,
                "item": item,
                "sequence": sequence,
            }),
        );
        assert_eq!(
            decode_envelope(&env, &mut tracker),
            vec![RealtimeEvent::ToolItem {
                chat_id: "chat-1".into(),
                message_id: "msg-1".into(),
                item: item.clone(),
                completed,
            }]
        );
    }
}

#[test]
fn decodes_snapshot_and_done() {
    let mut tracker = SequenceTracker::default();
    let output = json!([{
        "type": "message",
        "id": "msg-item-1",
        "status": "in_progress",
        "role": "assistant",
        "content": [{ "type": "output_text", "text": "Hi" }],
    }]);
    let snapshot = envelope(
        KIND_CHAT_COMPLETION,
        json!({ "output": output, "sequence": 1 }),
    );
    assert_eq!(
        decode_envelope(&snapshot, &mut tracker),
        vec![RealtimeEvent::Snapshot {
            chat_id: "chat-1".into(),
            message_id: "msg-1".into(),
            output: output.as_array().unwrap().clone(),
            sequence: Some(1),
        }]
    );
    let done = envelope(
        KIND_CHAT_COMPLETION,
        json!({
            "done": true,
            "output": output,
            "title": "A Title",
            "usage": { "total_tokens": 3 },
        }),
    );
    assert_eq!(
        decode_envelope(&done, &mut tracker),
        vec![RealtimeEvent::Done {
            chat_id: "chat-1".into(),
            message_id: "msg-1".into(),
            title: Some("A Title".into()),
            output: output.as_array().unwrap().clone(),
            usage: Some(json!({ "total_tokens": 3 })),
        }]
    );
    // done cleared the baseline: a fresh stream starts at 1 again.
    assert_eq!(
        decode_envelope(&delta(DELTA_OUTPUT_TEXT, 1), &mut tracker),
        vec![RealtimeEvent::Delta {
            chat_id: "chat-1".into(),
            message_id: "msg-1".into(),
            delta: "He".into(),
            sequence: Some(1),
        }]
    );
}

#[test]
fn done_normalizes_empty_title_and_missing_usage() {
    let mut tracker = SequenceTracker::default();
    let done = envelope(
        KIND_CHAT_COMPLETION,
        json!({ "done": true, "output": [], "title": "" }),
    );
    assert_eq!(
        decode_envelope(&done, &mut tracker),
        vec![RealtimeEvent::Done {
            chat_id: "chat-1".into(),
            message_id: "msg-1".into(),
            title: None,
            output: vec![],
            usage: None,
        }]
    );
}

#[test]
fn duplicate_events_are_dropped_across_kinds() {
    let mut tracker = SequenceTracker::default();
    assert_eq!(
        decode_envelope(&delta(DELTA_OUTPUT_TEXT, 1), &mut tracker).len(),
        1
    );
    // Same sequence via a snapshot → duplicate, dropped.
    let snapshot = envelope(KIND_CHAT_COMPLETION, json!({ "output": [], "sequence": 1 }));
    assert_eq!(decode_envelope(&snapshot, &mut tracker), []);
    // Replayed delta → dropped.
    assert_eq!(
        decode_envelope(&delta(DELTA_OUTPUT_TEXT, 1), &mut tracker),
        []
    );
}

#[test]
fn gap_emits_resync_then_the_newer_event() {
    let mut tracker = SequenceTracker::default();
    let _ = decode_envelope(&delta(DELTA_OUTPUT_TEXT, 2), &mut tracker);
    let events = decode_envelope(&delta(DELTA_OUTPUT_TEXT, 5), &mut tracker);
    assert_eq!(
        events,
        vec![
            RealtimeEvent::Resync {
                chat_id: "chat-1".into(),
                message_id: "msg-1".into(),
                last_sequence: Some(2),
                got_sequence: 5,
            },
            RealtimeEvent::Delta {
                chat_id: "chat-1".into(),
                message_id: "msg-1".into(),
                delta: "He".into(),
                sequence: Some(5),
            },
        ]
    );
}

#[test]
fn unsequenced_snapshot_resets_the_baseline() {
    let mut tracker = SequenceTracker::default();
    let _ = decode_envelope(&delta(DELTA_OUTPUT_TEXT, 7), &mut tracker);
    // Approval pause: output without sequence drops the baseline.
    let pause = envelope(KIND_CHAT_COMPLETION, json!({ "output": [] }));
    assert_eq!(
        decode_envelope(&pause, &mut tracker),
        vec![RealtimeEvent::Snapshot {
            chat_id: "chat-1".into(),
            message_id: "msg-1".into(),
            output: vec![],
            sequence: None,
        }]
    );
    // Resumed stream at 1 is not a gap.
    let events = decode_envelope(&delta(DELTA_OUTPUT_TEXT, 1), &mut tracker);
    assert_eq!(events.len(), 1);
    assert!(matches!(events[0], RealtimeEvent::Delta { .. }));
}

#[test]
fn internal_events_are_suppressed() {
    let mut tracker = SequenceTracker::default();
    let mut env = delta(DELTA_OUTPUT_TEXT, 1);
    env.internal = true;
    assert_eq!(decode_envelope(&env, &mut tracker), []);
    // Suppression must not consume the sequence either.
    let events = decode_envelope(&delta(DELTA_OUTPUT_TEXT, 1), &mut tracker);
    assert_eq!(events.len(), 1);
}

#[test]
fn decodes_source_status_error_title() {
    let mut tracker = SequenceTracker::default();
    let citation = json!({
        "source": { "name": "Doc", "url": "https://example.test/doc" },
        "document": ["Doc"],
        "metadata": [{ "source": "https://example.test/doc", "name": "Doc" }],
    });
    assert_eq!(
        decode_envelope(&envelope(KIND_SOURCE, citation.clone()), &mut tracker),
        vec![RealtimeEvent::Source {
            chat_id: "chat-1".into(),
            message_id: "msg-1".into(),
            source: citation,
        }]
    );
    let status = json!({ "action": "tool", "description": "running", "done": false });
    assert_eq!(
        decode_envelope(&envelope(KIND_STATUS, status.clone()), &mut tracker),
        vec![RealtimeEvent::Status {
            chat_id: "chat-1".into(),
            message_id: "msg-1".into(),
            status,
        }]
    );
    assert_eq!(
        decode_envelope(
            &envelope(
                KIND_CHAT_MESSAGE_ERROR,
                json!({ "error": { "content": "boom" }, "done": true }),
            ),
            &mut tracker,
        ),
        vec![RealtimeEvent::Error {
            chat_id: "chat-1".into(),
            message_id: "msg-1".into(),
            message: "boom".into(),
        }]
    );
    // Object error content is stringified, never guessed.
    assert_eq!(
        decode_envelope(
            &envelope(
                KIND_CHAT_MESSAGE_ERROR,
                json!({ "error": { "content": { "detail": "bad" } } }),
            ),
            &mut tracker,
        ),
        vec![RealtimeEvent::Error {
            chat_id: "chat-1".into(),
            message_id: "msg-1".into(),
            message: "{\"detail\":\"bad\"}".into(),
        }]
    );
    // chat:title data is a plain string on the wire.
    assert_eq!(
        decode_envelope(&envelope(KIND_CHAT_TITLE, json!("New Title")), &mut tracker),
        vec![RealtimeEvent::Title {
            chat_id: "chat-1".into(),
            title: "New Title".into(),
        }]
    );
}

#[test]
fn done_with_error_emits_error_then_done() {
    let mut tracker = SequenceTracker::default();
    let env = envelope(
        KIND_CHAT_COMPLETION,
        json!({ "done": true, "output": [], "error": { "content": "provider down" } }),
    );
    let events = decode_envelope(&env, &mut tracker);
    assert!(
        matches!(events[0], RealtimeEvent::Error { ref message, .. } if message == "provider down")
    );
    assert!(matches!(events[1], RealtimeEvent::Done { .. }));
}

#[test]
fn unknown_kinds_and_inner_types_surface_verbatim() {
    let mut tracker = SequenceTracker::default();
    let unknown = envelope("chat:active", json!({ "pending_approval": false }));
    assert_eq!(
        decode_envelope(&unknown, &mut tracker),
        vec![RealtimeEvent::Unrecognized {
            envelope: unknown.clone()
        }]
    );
    let unknown_inner = envelope(
        KIND_RESPONSE_COMPLETION,
        json!({ "type": "response.completed", "sequence": 1 }),
    );
    let events = decode_envelope(&unknown_inner, &mut tracker);
    assert!(matches!(events[0], RealtimeEvent::Unrecognized { .. }));
    // Malformed delta (no `delta` string) is not guessed.
    let malformed = envelope(
        KIND_RESPONSE_COMPLETION,
        json!({ "type": DELTA_OUTPUT_TEXT, "sequence": 2 }),
    );
    assert!(matches!(
        decode_envelope(&malformed, &mut tracker)[0],
        RealtimeEvent::Unrecognized { .. }
    ));
    // Non-string chat:title is not guessed either.
    let bad_title = envelope(KIND_CHAT_TITLE, json!({ "title": "x" }));
    assert!(matches!(
        decode_envelope(&bad_title, &mut tracker)[0],
        RealtimeEvent::Unrecognized { .. }
    ));
}

#[test]
fn variant_envelopes_surface_verbatim_not_dropped() {
    // Regression: typing and data-only notices arrive on the same
    // `events` event name with fewer envelope keys. They must parse
    // (no silent ingest drop) and surface verbatim (rule 4).
    let mut tracker = SequenceTracker::default();
    // typing — no message_id (socket/main.py:1085-1096).
    let typing: EventEnvelope = serde_json::from_value(json!({
        "chat_id": "chat-1",
        "user_id": "user-1",
        "user": { "id": "user-1", "name": "Synthetic" },
        "shared": true,
        "data": { "type": "typing", "data": { "typing": true } }
    }))
    .unwrap();
    assert_eq!(
        decode_envelope(&typing, &mut tracker),
        vec![RealtimeEvent::Unrecognized {
            envelope: typing.clone()
        }]
    );
    // access:updated — data only, no ids (socket/main.py:696).
    let access: EventEnvelope =
        serde_json::from_value(json!({ "data": { "type": "access:updated" } })).unwrap();
    assert_eq!(
        decode_envelope(&access, &mut tracker),
        vec![RealtimeEvent::Unrecognized {
            envelope: access.clone()
        }]
    );
    // chat:children — chat_id, no message_id (utils/subagents.py:639).
    let children: EventEnvelope = serde_json::from_value(json!({
        "chat_id": "chat-1", "data": { "type": "chat:children" }
    }))
    .unwrap();
    assert_eq!(
        decode_envelope(&children, &mut tracker),
        vec![RealtimeEvent::Unrecognized {
            envelope: children.clone()
        }]
    );
}

#[test]
fn message_kinds_missing_ids_surface_verbatim_and_never_fabricate() {
    let mut tracker = SequenceTracker::default();
    // A message-scoped kind without message_id is malformed: surface
    // verbatim, do not invent an id, do not consume the sequence.
    let mut no_message = delta(DELTA_OUTPUT_TEXT, 1);
    no_message.message_id = None;
    assert_eq!(
        decode_envelope(&no_message, &mut tracker),
        vec![RealtimeEvent::Unrecognized {
            envelope: no_message.clone()
        }]
    );
    let mut no_chat = envelope(KIND_CHAT_TITLE, json!("New Title"));
    no_chat.chat_id = None;
    assert_eq!(
        decode_envelope(&no_chat, &mut tracker),
        vec![RealtimeEvent::Unrecognized {
            envelope: no_chat.clone()
        }]
    );
    // The real stream is unaffected: sequence 1 still applies.
    let events = decode_envelope(&delta(DELTA_OUTPUT_TEXT, 1), &mut tracker);
    assert!(matches!(
        events[0],
        RealtimeEvent::Delta {
            sequence: Some(1),
            ..
        }
    ));
}

#[test]
fn shared_chat_room_copies_decode_normally() {
    // Shared copies carry user_id + shared:true alongside both ids
    // (socket/main.py:1947-1958); decoding is identical to direct events.
    let mut tracker = SequenceTracker::default();
    let mut shared = delta(DELTA_OUTPUT_TEXT, 1);
    shared.user_id = Some("user-1".into());
    shared.shared = Some(true);
    assert_eq!(
        decode_envelope(&shared, &mut tracker),
        vec![RealtimeEvent::Delta {
            chat_id: "chat-1".into(),
            message_id: "msg-1".into(),
            delta: "He".into(),
            sequence: Some(1),
        }]
    );
}
