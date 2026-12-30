//! Semantic + hybrid search tests (mock stores; no network).
#![allow(missing_docs, clippy::assert_is_empty)]

use std::sync::{Arc, Mutex};

use uuid::Uuid;

use crate::error::ServerError;
use crate::infra::search_mocks::{MockSearchEmbedding, MockSessionSearchStore};
use crate::knowledge::embedder::{embed_text, DeterministicEmbedder, Embedder};
use crate::store::{MessageToEmbed, NewMessageEmbedding, SearchHit, SessionSearchStore};

use super::service::SearchService;
use super::types::{SearchQuery, SearchScope};

fn query(q: &str) -> SearchQuery {
    SearchQuery {
        q: q.to_string(),
        scope: None,
        fields: None,
        limit: None,
    }
}

struct FailingEmbedder;

#[async_trait::async_trait]
impl Embedder for FailingEmbedder {
    async fn embed(&self, _texts: &[String]) -> Result<Vec<Vec<f32>>, ServerError> {
        Err(ServerError::Downstream("embedder down".into()))
    }
}

#[tokio::test]
async fn semantic_hit_carries_semantic_kind_and_no_highlights() {
    let owner = Uuid::now_v7();
    let session = Uuid::now_v7();
    let content = "how to configure the deployment pipeline";
    let store = MockSessionSearchStore::new();
    store.insert_embedding(MockSearchEmbedding {
        user_id: owner,
        session_id: session,
        title: Some("Deploy".into()),
        content: content.to_string(),
        embedding: embed_text(content),
    });
    let svc = SearchService::with_embedder(Arc::new(store), Arc::new(DeterministicEmbedder));

    let result = svc
        .search(owner, query("deployment pipeline configuration"))
        .await
        .unwrap();
    assert_eq!(result.matches.len(), 1);
    let hit = &result.matches[0];
    assert_eq!(hit.session_id, session);
    assert_eq!(hit.kind, "semantic");
    assert_eq!(hit.title.as_deref(), Some("Deploy"));
    assert!(hit.highlights.is_empty());
    assert!((0.0..=1.0).contains(&hit.score));
    assert!(result.complete);
    assert!(!result.has_more);
}

#[tokio::test]
async fn embedder_failure_degrades_to_lexical_only() {
    let owner = Uuid::now_v7();
    let session = Uuid::now_v7();
    let store = MockSessionSearchStore::with_messages(vec![
        crate::infra::search_mocks::MockSearchMessage::new(
            session,
            None,
            "user",
            "deploy the pipeline tonight",
            chrono::Utc::now(),
        )
        .for_user(owner),
    ]);
    let svc = SearchService::with_embedder(Arc::new(store), Arc::new(FailingEmbedder));

    let result = svc.search(owner, query("pipeline")).await.unwrap();
    assert_eq!(result.matches.len(), 1);
    assert_eq!(result.matches[0].kind, "prompt");
    assert!(result.complete);
    assert!(result.progress.is_none());
}

struct BackfillStore {
    recorded: Arc<Mutex<Vec<NewMessageEmbedding>>>,
}

#[async_trait::async_trait]
impl SessionSearchStore for BackfillStore {
    async fn search(
        &self,
        _user_id: Uuid,
        _query: &str,
        _limit: i64,
    ) -> Result<Vec<SearchHit>, ServerError> {
        Ok(Vec::new())
    }

    async fn search_semantic(
        &self,
        _user_id: Uuid,
        _query_embedding: &[f32],
        _limit: i64,
    ) -> Result<Vec<SearchHit>, ServerError> {
        Ok(Vec::new())
    }

    async fn unembedded_messages(
        &self,
        _user_id: Uuid,
        _limit: i64,
    ) -> Result<Vec<MessageToEmbed>, ServerError> {
        Ok(vec![
            MessageToEmbed {
                message_id: Uuid::from_u128(1),
                chat_id: Uuid::from_u128(2),
                user_id: Uuid::nil(),
                kind: "prompt".into(),
                content: "deploy the pipeline".into(),
            },
            MessageToEmbed {
                message_id: Uuid::from_u128(3),
                chat_id: Uuid::from_u128(2),
                user_id: Uuid::nil(),
                kind: "response".into(),
                content: "the pipeline is green".into(),
            },
        ])
    }

    async fn index_embeddings(&self, rows: Vec<NewMessageEmbedding>) -> Result<u64, ServerError> {
        self.recorded.lock().unwrap().extend(rows.clone());
        Ok(rows.len() as u64)
    }

    async fn embedding_coverage(&self, _user_id: Uuid) -> Result<(i64, i64), ServerError> {
        Ok((2, 2))
    }
}

#[tokio::test]
async fn search_backfills_unembedded_messages_via_embedder() {
    let recorded = Arc::new(Mutex::new(Vec::new()));
    let store = BackfillStore {
        recorded: recorded.clone(),
    };
    let svc = SearchService::with_embedder(Arc::new(store), Arc::new(DeterministicEmbedder));

    let result = svc.search(Uuid::nil(), query("pipeline")).await.unwrap();
    assert!(result.matches.is_empty());
    assert!(result.complete);

    let rows = recorded.lock().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].kind, "prompt");
    assert_eq!(rows[1].kind, "response");
    assert!(rows.iter().all(|r| r.embedding.len() == 384));
}

#[tokio::test]
async fn session_scope_applies_to_semantic_hits() {
    let owner = Uuid::now_v7();
    let in_scope = Uuid::now_v7();
    let out_scope = Uuid::now_v7();
    let content = "deployment pipeline notes";
    let store = MockSessionSearchStore::new();
    store.insert_embedding(MockSearchEmbedding {
        user_id: owner,
        session_id: in_scope,
        title: None,
        content: content.to_string(),
        embedding: embed_text(content),
    });
    store.insert_embedding(MockSearchEmbedding {
        user_id: owner,
        session_id: out_scope,
        title: None,
        content: content.to_string(),
        embedding: embed_text(content),
    });
    let svc = SearchService::with_embedder(Arc::new(store), Arc::new(DeterministicEmbedder));

    let mut q = query("deployment pipeline");
    q.scope = Some(SearchScope::Session {
        session_id: Some(in_scope),
    });
    let result = svc.search(owner, q).await.unwrap();
    assert_eq!(result.matches.len(), 1);
    assert_eq!(result.matches[0].session_id, in_scope);
    assert_eq!(result.matches[0].kind, "semantic");
}

#[tokio::test]
async fn http_search_returns_semantic_hits() {
    use crate::auth::flow_tests::{api_key, bearer_req, body_json, harness, send};
    use crate::knowledge::embedder::install_test_embedder;
    use axum::http::StatusCode;
    use serde_json::json;

    install_test_embedder(Arc::new(DeterministicEmbedder));
    let h = harness();
    let owner = Uuid::now_v7();
    let session = Uuid::now_v7();
    let content = "how to configure the deployment pipeline";
    h.search.insert_embedding(MockSearchEmbedding {
        user_id: owner,
        session_id: session,
        title: None,
        content: content.to_string(),
        embedding: embed_text(content),
    });

    let key = api_key(&h, owner).await;
    let response = send(
        &h.app,
        bearer_req(
            "POST",
            "/api/v1/search/sessions",
            &key,
            Some(json!({"q": "deployment pipeline configuration"})),
        ),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let body = body_json(response).await;
    let matches = body["matches"].as_array().unwrap();
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0]["sessionId"], json!(session));
    assert_eq!(matches[0]["kind"], json!("semantic"));
    assert!(matches[0]["highlights"].as_array().unwrap().is_empty());
}
