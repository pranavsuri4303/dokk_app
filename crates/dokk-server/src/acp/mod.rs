//! ACP (Agent Client Protocol) connector — drives external coding agents over
//! stdio JSON-RPC as additional backends alongside Dokk's own loop.
#![allow(missing_docs, clippy::missing_errors_doc)]

pub mod protocol;
pub mod runtime;
pub mod transport;

pub use runtime::{run_acp_session, AcpAgent, AcpTurnOutcome, PermissionMode};
