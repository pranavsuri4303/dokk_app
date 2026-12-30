//! HTTP DTOs for `POST /api/v1/search/sessions` (`docs/api/domains/search.json`).
#![allow(missing_docs)]

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Request body of `POST /api/v1/search/sessions`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchQuery {
    pub q: String,
    #[serde(default)]
    pub scope: Option<SearchScope>,
    #[serde(default)]
    pub fields: Option<Vec<String>>,
    #[serde(default)]
    pub limit: Option<i64>,
}

/// Search scope; `Global` when omitted.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum SearchScope {
    Global,
    Workspaces {
        #[serde(default, rename = "workspaceIds")]
        workspace_ids: Option<Vec<Uuid>>,
    },
    Session {
        #[serde(default, rename = "sessionId")]
        session_id: Option<Uuid>,
    },
}

/// One ranked session hit with its representative excerpt.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchMatch {
    pub session_id: Uuid,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub excerpt: String,
    pub highlights: Vec<HighlightSpan>,
    pub score: f64,
    pub kind: String,
}

/// Half-open UTF-16 code-unit highlight interval into [`SearchMatch::excerpt`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HighlightSpan {
    pub start: usize,
    pub end: usize,
}

/// Collected search response.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    pub matches: Vec<SearchMatch>,
    pub has_more: bool,
    pub complete: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<SearchProgress>,
}

/// Index-coverage state; present only when `complete` is false.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchProgress {
    pub state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub counts: Option<SearchProgressCounts>,
}

/// Indexed/total counts for incomplete coverage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchProgressCounts {
    pub indexed: i64,
    pub total: i64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn search_result_serializes_contract_keys() {
        let result = SearchResult {
            matches: vec![SearchMatch {
                session_id: Uuid::nil(),
                title: Some("Deploy plan".into()),
                excerpt: "deploy the pipeline".into(),
                highlights: vec![HighlightSpan { start: 11, end: 19 }],
                score: 3.0,
                kind: "prompt".into(),
            }],
            has_more: true,
            complete: true,
            progress: None,
        };
        let body = serde_json::to_value(&result).unwrap();
        assert_eq!(body["hasMore"], json!(true));
        assert_eq!(body["complete"], json!(true));
        assert!(body.get("progress").is_none());
        let hit = &body["matches"][0];
        assert_eq!(hit["sessionId"], json!(Uuid::nil().to_string()));
        assert_eq!(hit["title"], json!("Deploy plan"));
        assert_eq!(hit["excerpt"], json!("deploy the pipeline"));
        assert_eq!(hit["highlights"][0]["start"], json!(11));
        assert_eq!(hit["highlights"][0]["end"], json!(19));
        assert_eq!(hit["score"], json!(3.0));
        assert_eq!(hit["kind"], json!("prompt"));

        let untitled = SearchMatch {
            session_id: Uuid::nil(),
            title: None,
            excerpt: String::new(),
            highlights: Vec::new(),
            score: 2.0,
            kind: "response".into(),
        };
        let body = serde_json::to_value(&untitled).unwrap();
        assert!(body.get("title").is_none());
    }

    #[test]
    fn search_query_deserializes_defaults_and_camel_case_scope() {
        let bare: SearchQuery = serde_json::from_str(r#"{"q":"hello"}"#).unwrap();
        assert_eq!(bare.q, "hello");
        assert!(bare.scope.is_none());
        assert!(bare.fields.is_none());
        assert!(bare.limit.is_none());

        let scoped: SearchQuery = serde_json::from_str(
            r#"{"q":"hello","scope":{"kind":"workspaces","workspaceIds":["00000000-0000-0000-0000-000000000001"]},"fields":["prompt","tool-call"],"limit":5}"#,
        )
        .unwrap();
        assert_eq!(
            scoped.scope,
            Some(SearchScope::Workspaces {
                workspace_ids: Some(vec![Uuid::from_u128(1)])
            })
        );
        assert_eq!(
            scoped.fields,
            Some(vec!["prompt".to_string(), "tool-call".to_string()])
        );
        assert_eq!(scoped.limit, Some(5));

        let session: SearchQuery = serde_json::from_str(
            r#"{"q":"hello","scope":{"kind":"session","sessionId":"00000000-0000-0000-0000-000000000002"}}"#,
        )
        .unwrap();
        assert_eq!(
            session.scope,
            Some(SearchScope::Session {
                session_id: Some(Uuid::from_u128(2))
            })
        );
        let global: SearchQuery =
            serde_json::from_str(r#"{"q":"hello","scope":{"kind":"global"}}"#).unwrap();
        assert_eq!(global.scope, Some(SearchScope::Global));
    }

    #[test]
    fn search_query_rejects_unknown_scope_kind() {
        let parsed: Result<SearchQuery, _> =
            serde_json::from_str(r#"{"q":"hello","scope":{"kind":"everywhere"}}"#);
        assert!(parsed.is_err());
    }
}
