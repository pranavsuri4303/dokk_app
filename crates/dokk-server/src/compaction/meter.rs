//! Token metering and range derivation for compaction.
#![allow(missing_docs)]

use serde_json::Value;

use crate::store::MessageRecord;

/// Characters-per-token divisor for the shadowed-token estimate.
pub const CHARS_PER_TOKEN: usize = 4;

/// Plain text of a stored message `content` JSON value (string or block list),
/// mirroring [`crate::store::search::content_text`] for the `Value` form.
#[must_use]
pub(crate) fn render_content(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        Value::Array(blocks) => blocks
            .iter()
            .filter_map(|block| {
                block.as_str().or_else(|| {
                    block
                        .get("text")
                        .or_else(|| block.get("content"))
                        .and_then(Value::as_str)
                })
            })
            .collect::<Vec<_>>()
            .join(" "),
        Value::Object(obj) => obj
            .get("text")
            .or_else(|| obj.get("content"))
            .and_then(Value::as_str)
            .map_or_else(|| value.to_string(), str::to_string),
        other => other.to_string(),
    }
}

/// Plain text of one message: role prefix plus rendered content. Used by the
/// token meter and the summarizer transcript.
#[must_use]
pub(crate) fn render_message(msg: &MessageRecord) -> String {
    let body = msg
        .content
        .as_ref()
        .map_or_else(String::new, render_content);
    format!("{}: {body}", msg.role)
}

/// Estimated shadowed token count of `messages` (chars/4 heuristic, at least 1
/// when non-empty).
#[must_use]
pub fn estimate_tokens(messages: &[MessageRecord]) -> i32 {
    if messages.is_empty() {
        return 0;
    }
    let chars: usize = messages
        .iter()
        .map(|m| render_message(m).chars().count())
        .sum();
    let tokens = chars.saturating_add(CHARS_PER_TOKEN - 1) / CHARS_PER_TOKEN;
    i32::try_from(tokens).unwrap_or(i32::MAX).max(1)
}

/// Inclusive 0-based surface-position span `{start, end}` covering all of
/// `messages`, or `None` when there is nothing to shadow.
#[must_use]
pub fn derive_range(messages: &[MessageRecord]) -> Option<Value> {
    if messages.is_empty() {
        return None;
    }
    let end = i64::try_from(messages.len() - 1).unwrap_or(i64::MAX);
    Some(serde_json::json!({ "start": 0, "end": end }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use uuid::Uuid;

    fn message(content: Value, role: &str) -> MessageRecord {
        MessageRecord {
            id: Uuid::now_v7(),
            chat_id: Uuid::now_v7(),
            user_id: None,
            parent_id: None,
            role: role.to_string(),
            content: Some(content),
            output: None,
            model_id: None,
            files: None,
            sources: None,
            meta: None,
            usage: None,
            error: None,
            status_history: None,
            done: None,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        }
    }

    #[test]
    fn render_content_handles_string_object_array_and_null() {
        assert_eq!(render_content(&json!("hello")), "hello");
        assert_eq!(render_content(&json!({"text": "m1"})), "m1");
        assert_eq!(
            render_content(&json!([{"text": "a"}, "b", {"content": "c"}])),
            "a b c"
        );
        assert_eq!(render_content(&Value::Null), "");
    }

    #[test]
    fn estimate_tokens_is_zero_for_empty_and_chars_div_4_otherwise() {
        assert_eq!(estimate_tokens(&[]), 0);
        // "user: hello" is 11 chars -> ceil(11 / 4) == 3.
        let msg = message(json!("hello"), "user");
        assert_eq!(estimate_tokens(&[msg]), 3);
        // Two messages of 8 chars each -> 16 chars -> 4 tokens.
        let a = message(json!("m0"), "user");
        let b = message(json!("m1"), "user");
        assert_eq!(estimate_tokens(&[a, b]), 4);
    }

    #[test]
    fn derive_range_is_none_for_empty_and_covers_full_span_otherwise() {
        assert_eq!(derive_range(&[]), None);
        let messages = vec![
            message(json!("m0"), "user"),
            message(json!("m1"), "user"),
            message(json!("m2"), "user"),
        ];
        assert_eq!(
            derive_range(&messages),
            Some(json!({ "start": 0, "end": 2 }))
        );
    }
}
