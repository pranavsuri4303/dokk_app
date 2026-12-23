//! Lane 1.4 realtime FFI: `subscribe(chat_id, listener)` over socket.io.
//! Flat `DokkStreamEvent` mapping, idempotent cancellation. Wire envelopes
//! never cross (P2/R5): opaque vendor payloads ride as JSON strings.

mod controller_ext;
mod events;
mod mapping;
mod subscription;

#[cfg(test)]
mod tests;
