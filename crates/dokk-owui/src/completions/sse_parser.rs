//! SSE line parser: incremental and one-shot parsing of `data:` lines.

use super::types::{ChatChunk, SseItem};

/// Incremental SSE line parser.
///
/// Feed raw text as it arrives; only lines terminated by `\n` are processed,
/// so a chunk that splits mid-JSON line is held until the next push.
#[derive(Debug, Default)]
pub struct SseParser {
    pending: String,
}

impl SseParser {
    /// New empty parser.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Append text and return all items completed by this append.
    pub fn push(&mut self, text: &str) -> Vec<SseItem> {
        let mut items = Vec::new();
        for ch in text.chars() {
            if ch == '\n' {
                let line = std::mem::take(&mut self.pending);
                if let Some(item) = SseParser::handle_line(&line) {
                    items.push(item);
                }
            } else {
                self.pending.push(ch);
            }
        }
        items
    }

    /// Flush a trailing unterminated line (stream end without final `\n`).
    pub fn finish(&mut self) -> Vec<SseItem> {
        let line = std::mem::take(&mut self.pending);
        SseParser::handle_line(&line).into_iter().collect()
    }

    fn handle_line(raw: &str) -> Option<SseItem> {
        let line = raw.trim_end_matches('\r');
        // SSE comments, field lines other than `data:`, and blank separator
        // lines carry no chunk payload.
        let rest = line.strip_prefix("data:")?;
        let payload = rest.strip_prefix(' ').unwrap_or(rest).trim();
        if payload == "[DONE]" {
            return Some(SseItem::Done);
        }
        if payload.is_empty() {
            return None;
        }
        match serde_json::from_str::<ChatChunk>(payload) {
            Ok(chunk) => Some(SseItem::Chunk(chunk)),
            Err(_) => Some(SseItem::Malformed(payload.to_string())),
        }
    }
}

/// Parse a complete SSE buffer in one shot.
///
/// A trailing line without a final `\n` is treated as complete here (this is
/// the whole-buffer convenience API; use [`SseParser`] for incremental input).
#[must_use]
pub fn parse_sse_lines(buf: &str) -> Vec<SseItem> {
    let mut parser = SseParser::new();
    let mut items = parser.push(buf);
    items.extend(parser.finish());
    items
}
