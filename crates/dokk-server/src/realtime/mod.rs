//! Owned-server realtime: `socket.io` at `/ws/socket.io` (contract `docs/api/domains/realtime.json`).
#![allow(
    missing_docs,
    clippy::doc_markdown,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc
)]

pub mod auth;
pub mod chat_events;
pub mod context;
pub mod emit;
pub mod envelope;
pub mod handle;
pub mod mount;
pub mod state;

#[cfg(test)]
mod auth_tests;
#[cfg(test)]
mod flow_tests;
#[cfg(test)]
mod logic_tests;
#[cfg(test)]
mod mount_tests;
#[cfg(test)]
mod test_support;

pub use context::RealtimeContext;
pub use handle::SocketIoRealtime;
pub use mount::{build_socket_io, SocketMount, SOCKETIO_PATH};
