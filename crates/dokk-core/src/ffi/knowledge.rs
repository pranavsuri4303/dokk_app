//! `knowledge` domain FFI surface.

use super::{DokkController, DokkError, DokkKnowledge};

#[uniffi::export]
impl DokkController {
    /// `GET /api/v1/knowledge/` — knowledge bases visible to this credential.
    ///
    /// # Errors
    ///
    /// See [`DokkError`].
    pub async fn list_knowledge(&self) -> Result<Vec<DokkKnowledge>, DokkError> {
        let entries = self
            .dispatch(|client| async move { client.list_knowledge().await })
            .await?;
        Ok(entries.iter().map(map_knowledge).collect())
    }
}

fn map_knowledge(e: &dokk_client::KnowledgeEntry) -> DokkKnowledge {
    DokkKnowledge {
        id: e.id.clone(),
        name: e.name.clone(),
        description: e.description.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ffi::test_support::api_key_controller;
    use dokk_client::{HttpMethod, MockTransport};
    use serde_json::json;
    use std::sync::Arc;

    #[tokio::test]
    async fn list_knowledge_maps_records() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            "/api/v1/knowledge/",
            200,
            json!({
                "items": [
                    { "id": "kb1", "name": "Docs", "description": "Project docs" },
                    { "id": "kb2", "name": "API Ref" }
                ],
                "total": 2
            }),
        );
        let c = api_key_controller(mock);
        let kbs = c.list_knowledge().await.unwrap();
        assert_eq!(
            kbs,
            vec![
                DokkKnowledge {
                    id: "kb1".into(),
                    name: "Docs".into(),
                    description: Some("Project docs".into()),
                },
                DokkKnowledge {
                    id: "kb2".into(),
                    name: "API Ref".into(),
                    description: None,
                },
            ]
        );
    }
}
