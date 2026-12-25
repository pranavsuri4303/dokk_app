//! `socket.io` server assembly: the layer the integrator mounts at `/ws/socket.io`
//! plus the `/` namespace handlers (CONNECT auth, `user-join`, `events:chat`).

use std::sync::Arc;

use serde_json::Value;
use socketioxide::extract::{AckSender, SocketRef, TryData};
use socketioxide::handler::ConnectHandler;
use socketioxide::layer::SocketIoLayer;
use socketioxide::SocketIo;

use crate::realtime::auth::{
    parse_connect_token, parse_rotation_token, verify_socket_token, SocketAuthRejection,
};
use crate::realtime::chat_events::{chat_room, decide_chat_event, user_room, ChatDecision};
use crate::realtime::context::RealtimeContext;
use crate::realtime::envelope::{chat_presence_envelope, EVENTS_EVENT_NAME};
use crate::realtime::handle::SocketIoRealtime;
use crate::realtime::state::SocketSessions;
use crate::store::realtime::{RealtimeHandle, SequenceAllocator};

/// Socket.IO endpoint path (contract `realtime.json` `/ws/socket.io`).
pub const SOCKETIO_PATH: &str = "/ws/socket.io";

/// What the integrator mounts and hands to other server lanes.
pub struct SocketMount {
    /// Tower layer intercepting `/ws/socket.io`; add via `build_router`'s `.layer`.
    pub layer: SocketIoLayer,
    /// Broadcast handle for `StoreSet` / completions wiring.
    pub handle: Arc<dyn RealtimeHandle>,
}

/// Build the `socket.io` server: mount layer + broadcast handle.
#[must_use]
pub fn build_socket_io(ctx: RealtimeContext) -> SocketMount {
    let sessions = Arc::new(SocketSessions::new());
    let sequences = Arc::new(SequenceAllocator::default());
    let (layer, io) = SocketIo::builder().req_path(SOCKETIO_PATH).build_layer();

    register_namespace(&io, ctx, sessions);

    let handle = Arc::new(SocketIoRealtime { io, sequences });
    SocketMount { layer, handle }
}

#[derive(Clone)]
struct HandlerState {
    ctx: RealtimeContext,
    sessions: Arc<SocketSessions>,
}

fn register_namespace(io: &SocketIo, ctx: RealtimeContext, sessions: Arc<SocketSessions>) {
    let state = HandlerState { ctx, sessions };

    let auth_state = state.clone();
    let middleware = async move |s: SocketRef,
                                 TryData(auth): TryData<Value>|
                -> Result<(), SocketAuthRejection> {
        let value = auth.ok().ok_or(SocketAuthRejection::MissingToken)?;
        let token = parse_connect_token(Some(&value)).ok_or(SocketAuthRejection::MissingToken)?;
        let identity = verify_socket_token(&auth_state.ctx, token).await?;
        auth_state.sessions.set(&s.id.to_string(), identity);
        Ok(())
    };

    let connect_state = state;
    let handler = async move |s: SocketRef| {
        let sid = s.id.to_string();
        let Some(identity) = connect_state.sessions.get(&sid) else {
            return;
        };
        // socket.io gives every socket a sid room; socketioxide needs it explicitly
        // so `except(sid)` can implement the vendor `skip_sid` emit argument.
        s.join(sid.clone());
        s.join(user_room(identity.user_id));

        let join_state = connect_state.clone();
        s.on(
            "user-join",
            move |s: SocketRef, TryData(data): TryData<Value>, ack: AckSender| {
                let state = join_state.clone();
                async move {
                    handle_user_join(&state, &s, data.ok().as_ref(), ack).await;
                }
            },
        );

        let chat_state = connect_state.clone();
        s.on(
            "events:chat",
            move |s: SocketRef, io: SocketIo, TryData(data): TryData<Value>, ack: AckSender| {
                let state = chat_state.clone();
                async move {
                    handle_chat_event(&state, &io, &s, data.ok().as_ref(), ack).await;
                }
            },
        );

        let disconnect_state = connect_state;
        s.on_disconnect(move |s: SocketRef, io: SocketIo| {
            let state = disconnect_state.clone();
            async move {
                state.sessions.remove(&s.id.to_string());
                let rooms: Vec<String> = s
                    .rooms()
                    .iter()
                    .filter_map(|room| room.strip_prefix("chat:").map(str::to_string))
                    .collect();
                for chat_id in rooms {
                    publish_presence(&io, &state, &chat_id).await;
                }
            }
        });
    };

    io.ns("/", handler.with(middleware));
}

async fn handle_user_join(
    state: &HandlerState,
    s: &SocketRef,
    data: Option<&Value>,
    ack: AckSender,
) {
    let Some(token) = data.and_then(parse_rotation_token) else {
        return;
    };
    let Ok(next) = verify_socket_token(&state.ctx, token).await else {
        return;
    };
    let sid = s.id.to_string();
    let Some(current) = state.sessions.get(&sid) else {
        return;
    };
    if current.user_id != next.user_id {
        // Vendor `_join_user` disconnects a rotation to another user (socket/main.py:767-769).
        let _ = s.clone().disconnect();
        return;
    }
    state.sessions.set(&sid, next.clone());
    let _ = ack.send(&next.ack());
}

async fn handle_chat_event(
    state: &HandlerState,
    io: &SocketIo,
    s: &SocketRef,
    data: Option<&Value>,
    ack: AckSender,
) {
    let Some(data) = data else {
        return;
    };
    let Some(identity) = state.sessions.get(&s.id.to_string()) else {
        return;
    };
    match decide_chat_event(&*state.ctx.chats, identity.user_id, data).await {
        ChatDecision::Join { chat_id } => {
            s.join(chat_room(&chat_id));
            publish_presence(io, state, &chat_id).await;
            let _ = ack.send(&true);
        }
        ChatDecision::Leave { chat_id } => {
            let room = chat_room(&chat_id);
            let was_member = s.rooms().iter().any(|r| r.as_ref() == room.as_str());
            s.leave(room);
            if was_member {
                publish_presence(io, state, &chat_id).await;
            }
            let _ = ack.send(&was_member);
        }
        ChatDecision::Deny => {
            let _ = ack.send(&false);
        }
        // Other `events:chat` types (typing, last_read_at) are outside this slice:
        // vendor returns None, so no ack is sent.
        ChatDecision::Ignore => {}
    }
}

async fn publish_presence(io: &SocketIo, state: &HandlerState, chat_id: &str) {
    let room = chat_room(chat_id);
    let sids: Vec<String> = io
        .within(room.clone())
        .sockets()
        .into_iter()
        .map(|socket| socket.id.to_string())
        .collect();
    let users = state.sessions.presence(sids);
    let payload = chat_presence_envelope(chat_id, &users);
    let _ = io.to(room).emit(EVENTS_EVENT_NAME, &payload).await;
}
