use std::sync::Arc;

use super::super::session::SessionState;

/// Subscribe handle. `cancel()` is idempotent and non-blocking; dropping the
/// handle cancels too, so a released Swift stream never leaks a room.
#[derive(uniffi::Object)]
pub struct DokkSubscription {
    pub(crate) state: Arc<SessionState>,
    pub(crate) id: u64,
}

#[uniffi::export]
impl DokkSubscription {
    /// Stop the pump and leave the chat room. Safe to call repeatedly and
    /// from inside `on_event` (no lock is held across the callback).
    ///
    /// # Panics
    ///
    /// Only if another thread panicked while holding the subscription table.
    pub fn cancel(&self) {
        let entry = self
            .state
            .subscriptions
            .lock()
            .expect("subscription table poisoned")
            .remove(&self.id);
        if let Some(entry) = entry {
            entry.handle.abort();
            let inner = Arc::clone(&self.state.inner);
            if let Some(runtime) = self.state.runtime.get() {
                runtime.spawn(async move {
                    let _ = inner.realtime.leave_chat(&entry.chat_id).await;
                });
            }
        }
    }
}

impl Drop for DokkSubscription {
    fn drop(&mut self) {
        self.cancel();
    }
}
