//! Chat completions — SSE delta parser and streaming (contract rule 3).

pub mod sse_parser;
pub mod stream;
#[cfg(test)]
mod tests;
pub mod types;

pub use sse_parser::{parse_sse_lines, SseParser};
pub use stream::{stream_sse, stream_sse_with};
pub use types::{
    ChatChunk, ChatMessage, ChunkChoice, ChunkDelta, CompletionRequest, Role, SseItem,
    COMPLETIONS_PATH,
};
