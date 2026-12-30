//! Native socket.io engine — socketio-next backend (R7 cfg-gated).
//!
//! This module compiles only under `cfg(all(not(target_arch = "wasm32"),
//! feature = "realtime"))`. WASM and feature-off builds omit it entirely.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

use serde_json::Value;
use tokio::sync::broadcast;

use socketio_next::{Client, ClientBuilder, ConnectionState, Event, TransportType};

use crate::auth::SessionTokens;
use crate::error::{scrub_secrets, DokkClientError};
use crate::realtime::{
    EventEnvelope, RealtimeEvent, EVENTS_CHAT_EVENT_NAME, EVENTS_EVENT_NAME, USER_JOIN_EVENT_NAME,
};

use super::client::SocketIoRealtime;
use super::decode::decode_envelope;
use super::payloads::{join_payload, leave_payload, rotation_payload};
use super::sequence::SequenceTracker;
use super::token_store::TokenStore;
use super::SOCKETIO_PATH;

/// Connection knobs for [`SocketIoRealtime::with_config`] (connect/ack timeout, backoff, retries).
#[derive(Debug, Clone)]
pub struct SocketIoConfig {
    /// Timeout for the initial connect attempt (handshake + CONNECT).
    pub connect_timeout: Duration,
    /// Timeout awaiting `events:chat` / `user-join` acks.
    pub ack_timeout: Duration,
    /// Initial reconnect backoff delay.
    pub reconnection_delay: Duration,
    /// Maximum reconnect backoff delay.
    pub reconnection_delay_max: Duration,
    /// Reconnect attempt cap; `None` = unlimited.
    pub reconnection_attempts: Option<u32>,
}

impl Default for SocketIoConfig {
    fn default() -> Self {
        Self {
            connect_timeout: Duration::from_secs(20),
            ack_timeout: Duration::from_secs(5),
            reconnection_delay: Duration::from_secs(1),
            reconnection_delay_max: Duration::from_secs(5),
            reconnection_attempts: None,
        }
    }
}

pub(super) struct NativeState {
    pub(super) token: TokenStore,
    /// Chats joined on the current connection; re-joined after reconnect
    /// because server rooms are per-sid (`socket/main.py:1099-1113`).
    pub(super) rooms: StdMutex<BTreeSet<String>>,
    pub(super) tracker: StdMutex<SequenceTracker>,
    pub(super) client: StdMutex<Option<Client>>,
    pub(super) events_tx: broadcast::Sender<RealtimeEvent>,
}

impl NativeState {
    fn client_handle(&self) -> Result<Client, DokkClientError> {
        self.client
            .lock()
            .expect("client slot poisoned")
            .clone()
            .ok_or_else(|| DokkClientError::Network("realtime not connected".into()))
    }

    /// Decode and broadcast one incoming `events` payload. Non-envelope payloads dropped (rule 4).
    fn ingest(&self, event: &Event) {
        let Ok(envelope) = event.arg::<EventEnvelope>(0) else {
            return;
        };
        let decoded = {
            let mut tracker = self.tracker.lock().expect("sequence tracker poisoned");
            decode_envelope(&envelope, &mut tracker)
        };
        for decoded_event in decoded {
            let _ = self.events_tx.send(decoded_event);
        }
    }

    /// Re-join tracked chat rooms after (re)connect; refused joins drop from set.
    async fn rejoin_rooms(&self, client: &Client, ack_timeout: Duration) {
        let rooms: Vec<String> = self
            .rooms
            .lock()
            .expect("room set poisoned")
            .iter()
            .cloned()
            .collect();
        for chat_id in rooms {
            let joined = client
                .emit_with_ack(EVENTS_CHAT_EVENT_NAME, join_payload(&chat_id), ack_timeout)
                .await
                .ok()
                .and_then(|payload| payload.arg::<bool>(0).ok())
                .unwrap_or(false);
            if !joined {
                self.rooms
                    .lock()
                    .expect("room set poisoned")
                    .remove(&chat_id);
            }
        }
    }
}

/// Map socketio-next failures onto [`DokkClientError`], scrubbing any
/// server-supplied text (R9).
#[must_use]
pub fn map_socket_error(err: &socketio_next::Error) -> DokkClientError {
    use socketio_next::Error as SioError;
    let message = scrub_secrets(&err.to_string());
    match err {
        SioError::ConnectRejected { .. } | SioError::InvalidAuth(_) => {
            DokkClientError::Auth(message)
        }
        SioError::Json(_) | SioError::Protocol(_) => DokkClientError::Decode(message),
        _ => DokkClientError::Network(message),
    }
}

impl SocketIoRealtime {
    pub(crate) async fn connect_native(
        &self,
        session: &SessionTokens,
    ) -> Result<(), DokkClientError> {
        // Replace any previous connection; tracked rooms survive and are
        // re-joined by the state-change handler on the new CONNECT.
        let previous = self
            .state
            .client
            .lock()
            .expect("client slot poisoned")
            .take();
        if let Some(old) = previous {
            let _ = old.disconnect().await;
        }
        self.state.token.set(&session.access_token);

        let token = self.state.token.clone();
        let mut builder =
            ClientBuilder::new(self.base.clone())
                .path(SOCKETIO_PATH)
                .transport_type(TransportType::Websocket)
                .timeout(self.config.connect_timeout)
                .reconnection(true)
                // The 30 s server auth sweep disconnects expired sockets
                // (socket/main.py:514-545); reconnect picks up the fresh token.
                .reconnect_on_disconnect(true)
                .reconnection_delay(self.config.reconnection_delay)
                .reconnection_delay_max(self.config.reconnection_delay_max)
                // Re-evaluated before EVERY connect/reconnect (spike §6).
                .auth_with(move || {
                    let token = token.clone();
                    async move {
                        super::payloads::connect_auth_payload(&token.get().unwrap_or_default())
                    }
                });
        if let Some(attempts) = self.config.reconnection_attempts {
            builder = builder.reconnection_attempts(attempts);
        }

        let shared = Arc::clone(&self.state);
        builder = builder.on(EVENTS_EVENT_NAME, move |event: Event, _client: Client| {
            let shared = Arc::clone(&shared);
            async move {
                shared.ingest(&event);
            }
        });

        let shared = Arc::clone(&self.state);
        let ack_timeout = self.config.ack_timeout;
        builder = builder.on_state_change(move |state: ConnectionState, client: Client| {
            let shared = Arc::clone(&shared);
            async move {
                if matches!(state, ConnectionState::Connected { .. }) {
                    shared.rejoin_rooms(&client, ack_timeout).await;
                }
            }
        });

        let client = builder
            .connect()
            .await
            .map_err(|err| map_socket_error(&err))?;
        *self.state.client.lock().expect("client slot poisoned") = Some(client);
        Ok(())
    }

    pub(crate) async fn room_request(
        &self,
        chat_id: &str,
        join: bool,
    ) -> Result<(), DokkClientError> {
        let client = self.state.client_handle()?;
        let payload = if join {
            join_payload(chat_id)
        } else {
            leave_payload(chat_id)
        };
        let ack = client
            .emit_with_ack(EVENTS_CHAT_EVENT_NAME, payload, self.config.ack_timeout)
            .await
            .map_err(|err| map_socket_error(&err))?;
        let accepted = ack.arg::<bool>(0).map_err(|e| {
            DokkClientError::Decode(format!("events:chat ack was not boolean: {e}"))
        })?;
        if !accepted {
            return Err(DokkClientError::Auth(format!(
                "server refused chat {}",
                if join { "join" } else { "leave" }
            )));
        }
        let mut rooms = self.state.rooms.lock().expect("room set poisoned");
        if join {
            rooms.insert(chat_id.to_string());
        } else {
            rooms.remove(chat_id);
        }
        Ok(())
    }

    pub(crate) async fn rotate_token_native(
        &self,
        session: &SessionTokens,
    ) -> Result<(), DokkClientError> {
        // Update the store FIRST so a concurrent reconnect's auth_with
        // already presents the new token.
        self.state.token.set(&session.access_token);
        let client = self.state.client_handle()?;
        let ack = client
            .emit_with_ack(
                USER_JOIN_EVENT_NAME,
                rotation_payload(&session.access_token),
                self.config.ack_timeout,
            )
            .await
            .map_err(|err| map_socket_error(&err))?;
        let identity = ack.arg::<Value>(0).map_err(|e| {
            DokkClientError::Decode(format!("user-join ack was not an object: {e}"))
        })?;
        if identity.get("id").and_then(Value::as_str).is_some()
            && identity.get("name").and_then(Value::as_str).is_some()
        {
            Ok(())
        } else {
            Err(DokkClientError::Auth(
                "user-join rotation refused by server".into(),
            ))
        }
    }

    pub(crate) async fn disconnect_native(&self) -> Result<(), DokkClientError> {
        let client = self
            .state
            .client
            .lock()
            .expect("client slot poisoned")
            .take();
        if let Some(client) = client {
            client
                .disconnect()
                .await
                .map_err(|err| map_socket_error(&err))?;
        }
        self.state.rooms.lock().expect("room set poisoned").clear();
        self.state
            .tracker
            .lock()
            .expect("sequence tracker poisoned")
            .clear();
        self.state.token.clear();
        Ok(())
    }
}
