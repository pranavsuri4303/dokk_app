//! Knowledge domain: `GET /api/v1/knowledge/` (vendor
//! `routers/knowledge.py` `GET /` under `/api/v1/knowledge` — trailing
//! slash, unlike the models compatibility route).

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::auth::AuthSource;
use crate::error::DokkClientError;
use crate::resources::send_json;
use crate::transport::{Transport, TransportRequest};

/// Path to the knowledge-base list (vendor `routers/knowledge.py` `GET /`
/// under `/api/v1/knowledge`).
pub const KNOWLEDGE_PATH: &str = "/api/v1/knowledge/";

/// Row of `GET /api/v1/knowledge/` — vendor `KnowledgeModel` fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnowledgeEntry {
    /// Knowledge-base uuid.
    pub id: String,
    /// Human-readable name.
    #[serde(default)]
    pub name: String,
    /// Description text.
    #[serde(default)]
    pub description: Option<String>,
}

/// Vendor `KnowledgeAccessListResponse` wrapper: `{ items, total }`.
#[derive(Debug, Deserialize)]
struct KnowledgeListResponse {
    #[serde(default)]
    items: Vec<KnowledgeEntry>,
    #[serde(rename = "total", default)]
    _total: i64,
}

/// Client for the knowledge domain, bound to a transport + credential by
/// [`crate::DokkClient::knowledge`].
#[derive(Clone)]
pub struct KnowledgeResource {
    transport: Arc<dyn Transport>,
    auth: AuthSource,
}

impl KnowledgeResource {
    /// Bind the domain to a transport and credential.
    #[must_use]
    pub fn new(transport: Arc<dyn Transport>, auth: AuthSource) -> Self {
        Self { transport, auth }
    }

    /// List knowledge bases visible to this credential.
    ///
    /// # Errors
    ///
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`].
    pub async fn list(&self) -> Result<Vec<KnowledgeEntry>, DokkClientError> {
        let list: KnowledgeListResponse = send_json(
            self.transport.as_ref(),
            TransportRequest::get(KNOWLEDGE_PATH, self.auth.clone()),
        )
        .await?;
        Ok(list.items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::MockTransport;
    use crate::transport::HttpMethod;
    use serde_json::json;

    #[tokio::test]
    async fn knowledge_list_decodes_vendor_items_wrapper() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            KNOWLEDGE_PATH,
            200,
            json!({
                "items": [
                    { "id": "kb1", "user_id": "u1", "name": "Docs", "description": "d",
                      "created_at": 1, "updated_at": 2 }
                ],
                "total": 1
            }),
        );
        let kbs = KnowledgeResource::new(mock, AuthSource::Anonymous)
            .list()
            .await
            .unwrap();
        assert_eq!(kbs.len(), 1);
        assert_eq!(kbs[0].name, "Docs");
        assert_eq!(kbs[0].description.as_deref(), Some("d"));
    }
}
