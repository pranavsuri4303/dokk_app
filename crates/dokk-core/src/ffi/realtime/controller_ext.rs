use std::sync::atomic::Ordering;
use std::sync::Arc;

use dokk_client::DokkClientError;

use super::super::session::{session_state, Subscription};
use super::super::{DokkController, DokkError};
use super::events::{DokkEventListener, DokkStreamEvent};
use super::mapping::{event_chat_id, map_event};
use super::subscription::DokkSubscription;

fn legacy_unimplemented() -> DokkError {
    DokkError::Unimplemented {
        hint: "realtime: socket.io engine by Lane 1.1; FFI streaming by Lane 1.4 — construct with DokkController.withSession".into(),
    }
}

#[uniffi::export]
impl DokkController {
    /// Connect the socket.io transport with fresh session tokens (rule 2).
    /// Sync kick-off on the core runtime; connect/join errors surface on
    /// `subscribe`. Legacy API-key controllers report `Unimplemented`.
    ///
    /// # Errors
    ///
    /// [`DokkError::Unimplemented`] on controllers without session support.
    pub fn realtime_connect(&self) -> Result<(), DokkError> {
        let state = session_state(self).ok_or_else(legacy_unimplemented)?;
        if let Some(runtime) = state.runtime.get() {
            let inner = Arc::clone(&state.inner);
            runtime.spawn(async move {
                let Ok(tokens) = inner.fresh_tokens().await else {
                    return;
                };
                if inner.realtime.socket_sid().is_none() {
                    let _ = inner.realtime.connect(&tokens).await;
                }
            });
        }
        Ok(())
    }

    /// Join a chat's event room and stream its events to `listener` until
    /// the returned handle is cancelled. Connects the socket first when
    /// needed; the real socket.io `sid` then rides completions (rule 3).
    ///
    /// # Errors
    ///
    /// `Unimplemented` without session support; `NotConfigured` without a
    /// session; `Auth`/`Network` when connect or the room join is refused.
    ///
    /// # Panics
    ///
    /// Only if another thread panicked while holding the subscription table.
    pub async fn subscribe(
        &self,
        chat_id: String,
        listener: Arc<dyn DokkEventListener>,
    ) -> Result<Arc<DokkSubscription>, DokkError> {
        let state = session_state(self).ok_or_else(legacy_unimplemented)?;
        let runtime = state.ensure_runtime(self).await?;
        state.ensure_refresh_loop(self).await?;
        let inner = Arc::clone(&state.inner);
        let join_chat = chat_id.clone();
        // Receiver first so no event between join and pump start is missed.
        let receiver = runtime
            .spawn(async move {
                let tokens = inner.fresh_tokens().await?;
                let receiver = inner.realtime.events();
                if inner.realtime.socket_sid().is_none() {
                    inner.realtime.connect(&tokens).await?;
                }
                inner.realtime.join_chat(&join_chat).await?;
                Ok::<_, DokkClientError>(receiver)
            })
            .await
            .map_err(|_| DokkError::Network)??;
        let id = state.next_sub_id.fetch_add(1, Ordering::SeqCst);
        let pump_chat = chat_id.clone();
        let pump = runtime.spawn(async move {
            let mut receiver = receiver;
            loop {
                match receiver.recv().await {
                    Ok(event) => {
                        if event_chat_id(&event) == Some(pump_chat.as_str()) {
                            // Off-lock, off-main: no Rust lock is held here.
                            listener.on_event(map_event(event));
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                        listener.on_event(DokkStreamEvent::Resync {
                            chat_id: pump_chat.clone(),
                            message_id: String::new(),
                            last_sequence: None,
                            got_sequence: 0,
                        });
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        });
        state
            .subscriptions
            .lock()
            .expect("subscription table poisoned")
            .insert(
                id,
                Subscription {
                    chat_id,
                    handle: pump,
                },
            );
        Ok(Arc::new(DokkSubscription { state, id }))
    }
}
