//! `models` domain FFI surface. Owning lane for extensions: Lane 1.3
//! (`GET /models/{id}`, metadata surface).

use super::{DokkController, DokkError, DokkModel};

#[uniffi::export]
impl DokkController {
    /// `GET /api/v1/models`.
    ///
    /// # Errors
    ///
    /// See [`DokkError`]: `NotConfigured`, `Auth`, `Network`, `Server`, `Decode`.
    pub async fn list_models(&self) -> Result<Vec<DokkModel>, DokkError> {
        let models = self
            .dispatch(|client| async move { client.list_models().await })
            .await?;
        Ok(models.iter().map(map_model).collect())
    }
}

fn map_model(m: &dokk_client::DokkClientModel) -> DokkModel {
    DokkModel {
        id: m.id.clone(),
        name: m.display().to_string(),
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
    async fn list_models_maps_records() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            "/api/v1/models",
            200,
            json!({
                "data": [
                    { "id": "qwen4-max", "name": "Qwen4 Max", "object": "model", "owned_by": "openai" },
                    { "id": "glm-5.4", "object": "model", "owned_by": "ollama" }
                ]
            }),
        );
        let c = api_key_controller(mock);
        let models = c.list_models().await.unwrap();
        assert_eq!(
            models,
            vec![
                DokkModel {
                    id: "qwen4-max".into(),
                    name: "Qwen4 Max".into()
                },
                DokkModel {
                    id: "glm-5.4".into(),
                    name: "glm-5.4".into()
                },
            ]
        );
    }
}
