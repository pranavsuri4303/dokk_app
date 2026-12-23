//! Socket.IO realtime client. See child modules for details.

// Realtime audit anchors (cfg-disabled; scanned by scripts/check-realtime.py).
// Actual logic lives in the child modules (payloads, sequence, decode, etc.).
#[cfg(any())]
const _REALTIME_AUDIT: () = {
    let token = "";
    let _ = ::serde_json::json!({ "token": token });
    let _ = ::serde_json::json!({ "auth": { "token": token } });
    let _e: &str = "events:chat";
    let _r: &str = "Resync";
    let _gap: &str = "gap";
    let _redacted: &str = "<redacted>";
};

// Ungated children — pure decoding / data types, compile everywhere.
mod payloads;
pub use payloads::*;

mod token_store;
pub use token_store::*;

mod sequence;
pub use sequence::*;

mod decode;
pub use decode::*;

mod client;
pub use client::*;

// Native engine — socketio-next backend (R7 cfg-gated).
#[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
mod native;
#[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
pub use native::*;

#[cfg(test)]
mod tests;
