//! Per-message monotonic sequence tracking (mirrors `Chat.svelte:1828-1876`).

use std::collections::HashMap;

/// Per-message sequence observation result (`Chat.svelte:1828-1876`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SequenceObservation {
    /// The event carries no `sequence`; no tracking applies.
    Unsequenced,
    /// In-order (or first) event — apply it.
    Apply,
    /// `sequence <= last` — a duplicate; skip it.
    Duplicate,
    /// `sequence > last + 1` — a gap; the consumer must re-fetch the chat
    /// over REST (the server stays the source of truth, R8).
    Gap {
        /// Last applied sequence (`None` before the first tracked event).
        last: Option<i64>,
        /// The sequence that exposed the gap.
        got: i64,
    },
}

/// Per-`(chat_id, message_id)` monotonic sequence tracker.
///
/// Duplicates skipped, gaps → resync, `done:true` clears, unsequenced snapshot resets
/// (mirrors `Chat.svelte:1828-1876`).
#[derive(Debug, Default)]
pub struct SequenceTracker {
    last: HashMap<(String, String), i64>,
}

impl SequenceTracker {
    /// Observe `sequence` for a message and record it unless duplicate.
    #[must_use]
    pub fn observe(
        &mut self,
        chat_id: &str,
        message_id: &str,
        sequence: Option<i64>,
    ) -> SequenceObservation {
        let Some(sequence) = sequence else {
            return SequenceObservation::Unsequenced;
        };
        let key = (chat_id.to_string(), message_id.to_string());
        let last = self.last.get(&key).copied();
        if let Some(last) = last {
            if sequence <= last {
                return SequenceObservation::Duplicate;
            }
        }
        let observation = if sequence > last.unwrap_or(0) + 1 {
            SequenceObservation::Gap {
                last,
                got: sequence,
            }
        } else {
            SequenceObservation::Apply
        };
        self.last.insert(key, sequence);
        observation
    }

    /// `done:true` — the stream is finished; forget its baseline.
    pub fn finish(&mut self, chat_id: &str, message_id: &str) {
        self.last
            .remove(&(chat_id.to_string(), message_id.to_string()));
    }

    /// Unsequenced output snapshot (approval pause) — drop the baseline
    /// so the resumed stream is not mistaken for a gap.
    pub fn reset(&mut self, chat_id: &str, message_id: &str) {
        self.finish(chat_id, message_id);
    }

    /// Forget every tracked stream (disconnect hygiene).
    pub fn clear(&mut self) {
        self.last.clear();
    }
}
