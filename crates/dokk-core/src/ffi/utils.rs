//! `utils` domain FFI surface — R6 stub until Wave 2a-2.
//!
//! No endpoints or records are modeled until the owning lane lands its
//! contract slice (R3/R4). Record names are pre-declared in
//! `docs/agents/_records.md`; the implementation pattern is in [`super`].

use super::{DokkController, DokkError};

#[uniffi::export]
impl DokkController {
    /// Placeholder for the `utils` surface (Wave 2a-2).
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
    pub fn list_utils(&self) -> Result<(), DokkError> {
        Err(DokkError::Unimplemented {
            hint: "utils: implemented by Wave 2a-2".into(),
        })
    }
}
