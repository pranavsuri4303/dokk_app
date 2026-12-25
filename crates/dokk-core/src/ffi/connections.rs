use super::{DokkController, DokkError};

#[uniffi::export]
impl DokkController {
    /// `connections` placeholder (Wave F client catch-up); records pre-declared in `_records.md` (R5).
    ///
    /// # Errors
    /// Always [`DokkError::Unimplemented`] naming the owning lane.
    #[allow(clippy::unused_self)]
    pub fn list_connections(&self) -> Result<(), DokkError> {
        Err(DokkError::Unimplemented {
            hint: "connections: implemented by Wave F client catch-up".into(),
        })
    }
}
