//! dokk-domain — pure domain types shared by Dokk clients and the owned
//! server: chat DAG (rule 1), realtime event shapes, error taxonomy.
//! WASM-clean: no transport, auth, or platform dependencies.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod chats;
pub mod error;
pub mod realtime;

pub use chats::{flatten_thread, ChatBody, ChatDoc, History, RawMessage};
pub use error::DokkClientError;
pub use realtime::{EventData, EventEnvelope, RealtimeEvent, RealtimeEventReceiver};
