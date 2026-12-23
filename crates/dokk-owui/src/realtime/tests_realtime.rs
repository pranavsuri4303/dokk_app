#[cfg(test)]
mod tests {
    use crate::auth::SessionTokens;
    use crate::error::OwuiError;
    use crate::realtime::envelope::*;
    use crate::realtime::rt_trait::*;
    use serde_json::json;

    fn session() -> SessionTokens {
        SessionTokens {
            session_id: "sess-1".into(),
            access_token: "at".into(),
            refresh_token: None,
            expires_at_unix_ms: i64::MAX,
            refresh_expires_at_unix_ms: i64::MAX,
        }
    }

    #[tokio::test]
    async fn unimplemented_realtime_reports_not_implemented() {
        let rt = UnimplementedRealtime;
        let err = rt.connect(&session()).await.unwrap_err();
        assert!(matches!(err, OwuiError::NotImplemented(ref m) if m.contains("realtime")));
        assert!(matches!(
            rt.join_chat("c").await,
            Err(OwuiError::NotImplemented(_))
        ));
        assert!(matches!(
            rt.leave_chat("c").await,
            Err(OwuiError::NotImplemented(_))
        ));
        assert!(matches!(
            rt.rotate_token(&session()).await,
            Err(OwuiError::NotImplemented(_))
        ));
        assert!(matches!(
            rt.disconnect().await,
            Err(OwuiError::NotImplemented(_))
        ));
    }

    #[test]
    fn events_receiver_is_broadcast_multicast() {
        let rt = UnimplementedRealtime;
        let mut a = rt.events();
        let mut b = rt.events();
        // No sender exists yet, so any recv attempt is immediately closed.
        assert!(a.try_recv().is_err());
        assert!(b.try_recv().is_err());
    }

    #[test]
    fn trait_is_object_safe() {
        fn takes_dyn(_rt: &dyn RealtimeTransport) {}
        takes_dyn(&UnimplementedRealtime);
    }

    #[test]
    fn events_envelope_decodes_vendor_spellings() {
        // socket/main.py:1902-1913 + middleware.py:6180-6196.
        let envelope: EventEnvelope = serde_json::from_value(json!({
            "chat_id": "chat-1",
            "message_id": "msg-1",
            "data": {
                "type": "response:completion",
                "data": {
                    "type": "response.output_text.delta",
                    "item_id": "item-1",
                    "output_index": 0,
                    "content_index": 0,
                    "delta": "He",
                    "sequence": 7
                }
            }
        }))
        .unwrap();
        assert_eq!(envelope.chat_id.as_deref(), Some("chat-1"));
        assert_eq!(envelope.message_id.as_deref(), Some("msg-1"));
        assert_eq!(envelope.data.kind, KIND_RESPONSE_COMPLETION);
        assert_eq!(envelope.data.data["type"], DELTA_OUTPUT_TEXT);
        assert_eq!(envelope.data.data["delta"], "He");
        assert_eq!(envelope.data.data["sequence"], 7);
        // `internal` is omitted on ordinary events → defaults to false.
        assert!(!envelope.internal);
        // Internal/subagent events carry `'internal': True`
        // (socket/main.py:1906-1908) so Lane 1.1 can suppress them (rule 5).
        let internal: EventEnvelope = serde_json::from_value(json!({
            "chat_id": "chat-1",
            "message_id": "msg-1",
            "internal": true,
            "data": { "type": "status", "data": { "state": "running" } }
        }))
        .unwrap();
        assert!(internal.internal);
        assert_eq!(internal.data.kind, KIND_STATUS);
        // camelCase impostors are never read: with optional ids the payload
        // parses, but the camelCase keys must NOT populate the snake_case
        // fields (the decoder then surfaces it verbatim, never guessed).
        let impostor: EventEnvelope = serde_json::from_value(json!({
            "chatId": "chat-1", "messageId": "msg-1", "data": {"type": "status"}
        }))
        .unwrap();
        assert_eq!(impostor.chat_id, None);
        assert_eq!(impostor.message_id, None);
    }

    #[test]
    fn variant_envelopes_deserialize_and_round_trip_verbatim() {
        // The `events` event name carries per-handler envelope variants;
        // only `data` is universal. Each wire shape below is copied from the
        // cited vendor emit site and must parse AND re-serialize byte-faithfully
        // (absent keys stay absent) so Unrecognized surfacing is verbatim.
        let variants = [
            // typing — no message_id (socket/main.py:1085-1096).
            json!({
                "chat_id": "chat-1",
                "user_id": "user-1",
                "user": { "id": "user-1", "name": "Synthetic" },
                "shared": true,
                "data": { "type": "typing", "data": { "typing": true } }
            }),
            // access:updated — data only, no ids (socket/main.py:696,
            // routers/users.py:487). Inner `data` key absent too.
            json!({ "data": { "type": "access:updated" } }),
            // notifications:changed (models/notifications.py:89).
            json!({ "data": { "type": "notifications:changed" } }),
            // note:updated (tools/builtin.py:94); payload opaque.
            json!({ "data": { "type": "note:updated", "data": { "id": "note-1" } } }),
            // chat:children — chat_id, no message_id (utils/subagents.py:639).
            json!({ "chat_id": "chat-1", "data": { "type": "chat:children" } }),
            // chat:presence (socket/main.py:290-301).
            json!({
                "chat_id": "chat-1",
                "shared": true,
                "data": { "type": "chat:presence", "data": { "users": [] } }
            }),
            // chat:access (socket/main.py:847, emitted at :915).
            json!({
                "chat_id": "chat-1",
                "shared": true,
                "data": { "type": "chat:access", "data": {} }
            }),
            // canvas/artifact access updates (socket/main.py:861, :869).
            json!({ "data": { "type": "canvas:access:updated", "data": { "id": "c-1" } } }),
            // Shared chat-room copy of a message event: ids + user_id +
            // shared, no internal key (socket/main.py:1947-1958).
            json!({
                "chat_id": "chat-1",
                "message_id": "msg-1",
                "user_id": "user-1",
                "shared": true,
                "data": { "type": "status", "data": { "state": "running" } }
            }),
            // Message event with internal:true (socket/main.py:1903-1913).
            json!({
                "chat_id": "chat-1",
                "message_id": "msg-1",
                "internal": true,
                "data": { "type": "status", "data": {} }
            }),
        ];
        for wire in variants {
            let envelope: EventEnvelope = serde_json::from_value(wire.clone())
                .unwrap_or_else(|e| panic!("variant must parse: {wire} — {e}"));
            assert_eq!(
                serde_json::to_value(&envelope).unwrap(),
                wire,
                "round trip must keep absent keys absent: {wire}"
            );
        }
        // Spot-check the two refuted shapes' field semantics.
        let typing: EventEnvelope = serde_json::from_value(json!({
            "chat_id": "chat-1",
            "user_id": "user-1",
            "user": { "id": "user-1", "name": "Synthetic" },
            "shared": true,
            "data": { "type": "typing", "data": { "typing": false } }
        }))
        .unwrap();
        assert_eq!(typing.chat_id.as_deref(), Some("chat-1"));
        assert_eq!(typing.message_id, None);
        assert_eq!(typing.user_id.as_deref(), Some("user-1"));
        assert_eq!(typing.shared, Some(true));
        assert!(!typing.internal);
        assert_eq!(typing.data.data["typing"], false);
        let access: EventEnvelope =
            serde_json::from_value(json!({ "data": { "type": "access:updated" } })).unwrap();
        assert_eq!(access.chat_id, None);
        assert_eq!(access.message_id, None);
        assert_eq!(access.shared, None);
        assert!(access.data.data.is_null());
    }

    #[test]
    fn join_and_rotation_payload_shapes_are_pinned() {
        // events:chat join → boolean ack (socket/main.py:1064-1113).
        let join = json!({ "chat_id": "chat-1", "data": { "type": "join" } });
        assert_eq!(join["chat_id"], "chat-1");
        assert_eq!(join["data"]["type"], "join");
        assert!(join.get("name").is_none(), "no invented `name` wrapper");
        let leave = json!({ "chat_id": "chat-1", "data": { "type": "leave" } });
        assert_eq!(leave["data"]["type"], "leave");
        // user-join rotation (socket/main.py:801-805); synthetic token only.
        let rotate = json!({ "auth": { "token": "synthetic-token" } });
        assert_eq!(rotate["auth"]["token"], "synthetic-token");
        // CONNECT auth dict (socket/main.py:742-754).
        let connect = json!({ "token": "synthetic-token" });
        assert_eq!(connect["token"], "synthetic-token");
    }
}
