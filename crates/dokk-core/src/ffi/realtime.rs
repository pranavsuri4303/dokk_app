//! `realtime` domain FFI surface — R6 stub until Lanes 1.1 + 1.4.
//!
//! No endpoints or records are modeled until the owning lane lands its
//! contract slice (R3/R4). Record names are pre-declared in
//! `docs/agents/_records.md`; the implementation pattern is in [`super`].

use super::{DokkController, DokkError};

#[uniffi::export]
impl DokkController {
    /// Placeholder for the `realtime` surface (Lanes 1.1 + 1.4).
    ///
    /// The socket.io engine (socketio-next behind the `RealtimeTransport` seam)
    /// is Lane 1.1; the event-listener FFI and real `session_id` are Lane 1.4.
    ///
    /// The owning lane replaces this signature with the real record surface
    /// following the pattern in [`super`].
    ///
    /// # Errors
    ///
    /// Always [`DokkError::Unimplemented`] naming the owning lane.
    // UniFFI object methods require `&self`; the owning lane's implementation
    // uses it via `dispatch`. The stub issues no request and reads no state.
    #[allow(clippy::unused_self)]
    pub fn realtime_connect(&self) -> Result<(), DokkError> {
        Err(DokkError::Unimplemented {
            hint: "realtime: socket.io engine by Lane 1.1; FFI streaming by Lane 1.4".into(),
        })
    }
}
