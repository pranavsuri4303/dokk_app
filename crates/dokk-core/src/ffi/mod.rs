//! The `UniFFI` surface, one file per domain (invariant R1).
//!
//! Every domain lane owns exactly one `ffi/<domain>.rs` file and adds its
//! exported methods there. Shared machinery lives in [`controller`] (the
//! `DokkController` object, the process-wide runtime, and the `dispatch`
//! seam), [`records`] (flat Swift-friendly records), and [`error`]
//! (`DokkError` + the vendor-verified mapping rules).
//!
//! ## How a domain lane adds its FFI block (the pattern every lane copies)
//!
//! 1. **Claim the file and the names.** Own `ffi/<domain>.rs` (R1) and the
//!    `Dokk<Name>` records pre-declared in `docs/agents/_records.md` (R5).
//!    Wire types (`dokk-owui` serde structs) never cross this boundary: map
//!    them to flat records in this file, with unit-explicit timestamp names.
//! 2. **One exported impl block per domain file.** Add a single
//!    `#[uniffi::export] impl DokkController { .. }` block. `UniFFI` merges
//!    blocks across modules into one Swift object; method names must be
//!    unique across the whole crate.
//! 3. **Route every async call through `dispatch`.** `self.dispatch(..)`
//!    (see [`controller`]) hops onto the controller-owned tokio runtime so
//!    reqwest always has a reactor, no matter which foreign thread polls the
//!    future. Never call `block_on` (deadlock risk inside the runtime), never
//!    build a second runtime, never let a panic escape across the FFI.
//! 4. **Flat types only (R5).** No `HashMap`, no generics, no async traits,
//!    no `dokk-owui` types in signatures. Timestamp fields name their unit
//!    (`_unix_s`, `_unix_ms`); normalize wire units in `dokk-owui` or in the
//!    mapper, explicitly, never by magnitude guess.
//! 5. **Errors (R6).** Return `Result<_, DokkError>`. Apply the route-scoped
//!    vendor `detail` mapping rules documented in [`error`] — never map a
//!    401 blindly. Unbuilt surface returns
//!    `DokkError::Unimplemented { hint }` naming the owning lane; never
//!    `todo!()` / `unimplemented!()`.
//! 6. **Tests alongside.** Unit-test the mappers and the error mapping in
//!    the same file (see [`models`], [`chats`], [`completions`] for the
//!    `MockTransport` pattern). Per-route wire-shape tests live in the
//!    `dokk-owui` domain lane (R4).
//!
//! Skeleton (what Lane 1.2's `ffi/folders.rs` will look like):
//!
//! ```ignore
//! use crate::ffi::{DokkController, DokkError};
//!
//! #[uniffi::export]
//! impl DokkController {
//!     /// `GET /api/v1/folders/`.
//!     ///
//!     /// # Errors
//!     ///
//!     /// See [`DokkError`].
//!     pub async fn list_folders(&self) -> Result<Vec<DokkFolder>, DokkError> {
//!         let rows = self
//!             .dispatch(|client| async move { client.folders().list().await })
//!             .await?;
//!         Ok(rows.iter().map(map_folder).collect())
//!     }
//! }
//! ```
//!
//! `models.rs` is the live reference implementation of this pattern.

mod chats;
mod completions;
mod controller;
mod error;
mod models;
mod records;

pub use controller::DokkController;
pub use error::{
    classify_auth_detail, AuthReaction, DokkError, DETAIL_ACCESS_PROHIBITED, DETAIL_DEFAULT,
    DETAIL_INVALID_TOKEN, DETAIL_INVALID_TOKEN_SESSION, DETAIL_NOT_AUTHENTICATED, DETAIL_NOT_FOUND,
    DETAIL_UNAUTHORIZED,
};
pub use records::{DokkChat, DokkMessage, DokkModel};

#[cfg(test)]
mod test_support;
