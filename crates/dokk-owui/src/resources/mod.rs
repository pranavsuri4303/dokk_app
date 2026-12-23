//! Per-domain resource clients for the `Open WebUI` REST surface.
//!
//! Rule 4: `/openapi.json` is disabled on rocket-server, so the versioned
//! contract and the vendored server source are the truth. Fields modeled here
//! are the vendor-verified wire fields; anything else is ignored by serde.
//!
//! Each domain lives in its own file (invariant R1) and is reached through an
//! [`crate::OwuiClient`] accessor (`client.chats()`, `client.models()`, ...).
//! Domains whose lanes have not landed yet are R6 stubs returning
//! [`OwuiError::NotImplemented`] with the owning lane named in the hint.

mod chats;
mod knowledge;
mod models;

pub use chats::{ChatListEntry, ChatsResource, CHATS_PATH};
pub use knowledge::{KnowledgeEntry, KnowledgeResource, KNOWLEDGE_PATH};
pub use models::{ModelInfo, ModelsResource, OwuiModel, MODELS_PATH};

use serde::de::DeserializeOwned;

use crate::error::OwuiError;
use crate::transport::{Transport, TransportRequest};

/// Send an auth-routed request and deserialize the JSON response.
///
/// The shared request path for resource domains: the credential rides on the
/// [`TransportRequest`] (rule 2 — the transport decides how it is presented),
/// non-2xx statuses surface as [`OwuiError::Http`] with a scrubbed snippet,
/// and the body is decoded into `T`.
///
/// # Errors
///
/// [`OwuiError::Http`] / [`OwuiError::Network`] / [`OwuiError::Decode`].
pub async fn send_json<T: DeserializeOwned>(
    transport: &dyn Transport,
    req: TransportRequest,
) -> Result<T, OwuiError> {
    let resp = transport.request(req).await?;
    resp.json()
}
