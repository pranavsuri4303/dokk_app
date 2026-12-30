//! Model-visible history after non-destructive shadow replacement.
#![allow(missing_docs)]

use crate::store::{CompactionRecord, MessageRecord};

use super::meter::render_content;

/// One entry of the model-visible history after shadow replacement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    pub role: String,
    pub content: String,
    /// True when this entry is a compaction summary checkpoint (not a raw
    /// message).
    pub is_summary: bool,
}

#[derive(Debug, Clone, Copy)]
struct Interval {
    start: i64,
    end: i64,
}

fn interval_of(record: &CompactionRecord) -> Option<Interval> {
    let obj = record.range_start.as_ref()?.as_object()?;
    let start = obj.get("start")?.as_i64()?;
    let end = obj.get("end")?.as_i64()?;
    let (lo, hi) = if start <= end {
        (start, end)
    } else {
        (end, start)
    };
    Some(Interval { start: lo, end: hi })
}

/// Replace every compaction's shadowed span with its summary checkpoint,
/// producing the model-visible history. Raw messages are never mutated.
///
/// `messages` must already be in surface order (oldest first). Compactions are
/// applied in span order; overlapping spans collapse with summaries emitted
/// oldest-first at the earliest covered position.
#[must_use]
pub fn shadow_history(
    messages: &[MessageRecord],
    compactions: &[CompactionRecord],
) -> Vec<HistoryEntry> {
    let mut intervals: Vec<(Interval, &CompactionRecord)> = compactions
        .iter()
        .filter_map(|record| interval_of(record).map(|interval| (interval, record)))
        .collect();
    intervals.sort_by(|a, b| {
        a.0.start
            .cmp(&b.0.start)
            .then_with(|| a.1.created_at.cmp(&b.1.created_at))
            .then_with(|| a.1.id.cmp(&b.1.id))
    });

    let len = messages.len();
    let mut out = Vec::new();
    let mut i = 0_usize;
    while i < len {
        let pos = i64::try_from(i).unwrap_or(i64::MAX);
        let covering: Vec<&CompactionRecord> = intervals
            .iter()
            .filter(|(interval, _)| interval.start <= pos && pos <= interval.end)
            .map(|(_, record)| *record)
            .collect();
        if covering.is_empty() {
            let msg = &messages[i];
            out.push(HistoryEntry {
                role: msg.role.clone(),
                content: msg
                    .content
                    .as_ref()
                    .map_or_else(String::new, render_content),
                is_summary: false,
            });
            i += 1;
        } else {
            let max_end = intervals
                .iter()
                .filter(|(interval, _)| interval.start <= pos && pos <= interval.end)
                .map(|(interval, _)| interval.end)
                .max()
                .unwrap_or(pos);
            for record in &covering {
                out.push(HistoryEntry {
                    role: "system".into(),
                    content: record.summary.clone(),
                    is_summary: true,
                });
            }
            i = usize::try_from(max_end.saturating_add(1)).unwrap_or(len);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use serde_json::json;
    use uuid::Uuid;

    fn message(seq: u8) -> MessageRecord {
        MessageRecord {
            id: Uuid::now_v7(),
            chat_id: Uuid::now_v7(),
            user_id: None,
            parent_id: None,
            role: "user".into(),
            content: Some(json!({"text": format!("m{seq}")})),
            output: None,
            model_id: None,
            files: None,
            sources: None,
            meta: None,
            usage: None,
            error: None,
            status_history: None,
            done: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }

    fn compaction(start: i64, end: i64, summary: &str) -> CompactionRecord {
        CompactionRecord {
            id: Uuid::now_v7(),
            session_id: Uuid::now_v7(),
            range_start: Some(json!({"start": start, "end": end})),
            summary: summary.to_string(),
            model: None,
            token_count: None,
            created_at: Utc::now(),
        }
    }

    fn contents(entries: &[HistoryEntry]) -> Vec<(&str, &str, bool)> {
        entries
            .iter()
            .map(|e| (e.role.as_str(), e.content.as_str(), e.is_summary))
            .collect()
    }

    #[test]
    fn without_compactions_returns_raw_messages() {
        let messages = vec![message(0), message(1)];
        let entries = shadow_history(&messages, &[]);
        assert_eq!(
            contents(&entries),
            vec![("user", "m0", false), ("user", "m1", false)]
        );
    }

    #[test]
    fn replaces_covered_range_with_summary_checkpoint() {
        let messages = vec![message(0), message(1), message(2)];
        let compactions = vec![compaction(0, 1, "S")];
        let entries = shadow_history(&messages, &compactions);
        assert_eq!(
            contents(&entries),
            vec![("system", "S", true), ("user", "m2", false)]
        );
    }

    #[test]
    fn handles_multiple_non_overlapping_ranges() {
        let messages = vec![message(0), message(1), message(2), message(3), message(4)];
        let compactions = vec![compaction(0, 1, "A"), compaction(3, 3, "B")];
        let entries = shadow_history(&messages, &compactions);
        assert_eq!(
            contents(&entries),
            vec![
                ("system", "A", true),
                ("user", "m2", false),
                ("system", "B", true),
                ("user", "m4", false),
            ]
        );
    }

    #[test]
    fn ignores_malformed_or_absent_ranges() {
        let messages = vec![message(0), message(1)];
        let mut absent = compaction(0, 1, "S");
        absent.range_start = None;
        let mut malformed = compaction(0, 1, "S");
        malformed.range_start = Some(json!({"nope": true}));
        let entries = shadow_history(&messages, &[absent, malformed]);
        assert_eq!(
            contents(&entries),
            vec![("user", "m0", false), ("user", "m1", false)]
        );
    }
}
