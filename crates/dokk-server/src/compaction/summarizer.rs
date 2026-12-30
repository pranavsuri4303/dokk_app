//! Model summarizer: writes the compaction checkpoint via a configured
//! provider route, with a deterministic non-destructive fallback.
#![allow(missing_docs, clippy::missing_errors_doc)]

use std::sync::Arc;

use futures::StreamExt;
use uuid::Uuid;

use crate::aux_models::service::AuxModelService;
use crate::aux_models::types::AuxModelTask;
use crate::completions::providers::{resolve_provider, Provider, ProviderMessage, ProviderRequest};
use crate::store::{MessageRecord, ModelStore};

use super::meter::render_message;

/// Outcome of one summarize call: the checkpoint text and the model that wrote
/// it (`None` when the deterministic fallback ran).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SummaryOutcome {
    pub summary: String,
    pub model: Option<String>,
}

/// Resolves a provider + model for the `compaction` aux task at call time,
/// then falls back to the first configured model, then to no summarizer.
pub struct Summarizer {
    models: Arc<dyn ModelStore>,
    aux: AuxModelService,
    openai: Option<Arc<dyn Provider>>,
    ollama: Option<Arc<dyn Provider>>,
}

impl Summarizer {
    #[must_use]
    pub fn new(
        models: Arc<dyn ModelStore>,
        aux: AuxModelService,
        openai: Option<Arc<dyn Provider>>,
        ollama: Option<Arc<dyn Provider>>,
    ) -> Self {
        Self {
            models,
            aux,
            openai,
            ollama,
        }
    }

    /// Summarize `messages`, recording the model that wrote the summary. Falls
    /// back to a deterministic placeholder (model `None`) when no provider or
    /// model is configured, or when the model call fails.
    pub async fn summarize(&self, user_id: Uuid, messages: &[MessageRecord]) -> SummaryOutcome {
        let Some((provider, model)) = self.resolve(user_id).await else {
            return fallback(messages);
        };
        let Ok(mut stream) = provider.stream(build_request(&model, messages)).await else {
            return fallback(messages);
        };
        let mut summary = String::new();
        while let Some(delta) = stream.next().await {
            match delta {
                Ok(delta) => {
                    if let Some(content) = delta.content {
                        summary.push_str(&content);
                    }
                }
                Err(_) => return fallback(messages),
            }
        }
        if summary.trim().is_empty() {
            return fallback(messages);
        }
        SummaryOutcome {
            summary,
            model: Some(model),
        }
    }

    async fn resolve(&self, user_id: Uuid) -> Option<(Arc<dyn Provider>, String)> {
        // The `compaction` aux route resolves against the model catalog via
        // `AuxModelService::resolve_route`, then the concrete model's
        // `base_model_id` selects a configured provider.
        let resolved = self
            .aux
            .resolve_route(user_id, AuxModelTask::Compaction, None)
            .await
            .ok()?;
        let model_id = resolved.model_id?;
        let record = self.models.get_model(&model_id).await.ok().flatten()?;
        let provider = resolve_provider(
            record.base_model_id.as_deref(),
            self.openai.as_ref(),
            self.ollama.as_ref(),
        )?;
        Some((provider, model_id))
    }
}

#[must_use]
fn fallback(messages: &[MessageRecord]) -> SummaryOutcome {
    SummaryOutcome {
        summary: fallback_summary(messages),
        model: None,
    }
}

/// Deterministic non-destructive fallback checkpoint used when no summarizer
/// model is configured or the summarize call fails.
#[must_use]
pub fn fallback_summary(messages: &[MessageRecord]) -> String {
    format!(
        "Compaction checkpoint: {} raw message(s) remain in the append-only session log and are shadowed by this placeholder summary (no summarizer model configured or the call failed).",
        messages.len()
    )
}

#[must_use]
fn build_request(model: &str, messages: &[MessageRecord]) -> ProviderRequest {
    let transcript = messages
        .iter()
        .map(render_message)
        .collect::<Vec<_>>()
        .join("\n");
    ProviderRequest {
        model: model.to_string(),
        messages: vec![
            ProviderMessage {
                role: "system".into(),
                content: "Summarize the conversation below into a concise checkpoint that preserves decisions, facts, and open tasks. Output only the summary text.".into(),
                tool_calls: None,
                tool_call_id: None,
            },
            ProviderMessage {
                role: "user".into(),
                content: transcript,
                tool_calls: None,
                tool_call_id: None,
            },
        ],
        tools: Vec::new(),
        tool_choice: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::completions::providers::{Delta, ProviderError, ProviderModel};
    use crate::infra::{MockAuxModelStore, MockConfigStore, MockModelStore};
    use crate::store::ModelRecord;
    use async_trait::async_trait;
    use chrono::Utc;
    use futures::stream;

    struct FakeProvider {
        fail: bool,
    }

    #[async_trait]
    impl Provider for FakeProvider {
        fn id(&self) -> &'static str {
            "fake"
        }

        async fn list_models(&self) -> Result<Vec<ProviderModel>, ProviderError> {
            Ok(vec![])
        }

        async fn stream(
            &self,
            _req: ProviderRequest,
        ) -> Result<futures::stream::BoxStream<'static, Result<Delta, ProviderError>>, ProviderError>
        {
            if self.fail {
                return Err(ProviderError::Upstream("boom".into()));
            }
            let deltas = vec![
                Ok(Delta::content("Concise ")),
                Ok(Delta::content("summary.")),
                Ok(Delta::finish("stop")),
            ];
            Ok(stream::iter(deltas).boxed())
        }
    }

    fn aux(models: Arc<dyn ModelStore>) -> AuxModelService {
        AuxModelService::with_catalog(
            Arc::new(MockAuxModelStore::default()),
            Arc::new(MockConfigStore::default()),
            models,
        )
    }

    async fn model_store(id: &str) -> Arc<MockModelStore> {
        let store = Arc::new(MockModelStore::default());
        store
            .insert(ModelRecord {
                id: id.to_string(),
                user_id: None,
                base_model_id: None,
                name: "Test model".into(),
                meta: None,
                params: None,
                is_active: true,
                created_at: Utc::now(),
                updated_at: Utc::now(),
            })
            .await;
        store
    }

    fn message(seq: u8) -> MessageRecord {
        MessageRecord {
            id: Uuid::now_v7(),
            chat_id: Uuid::now_v7(),
            user_id: None,
            parent_id: None,
            role: "user".into(),
            content: Some(serde_json::json!({"text": format!("m{seq}")})),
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

    #[tokio::test]
    async fn summarize_records_model_when_provider_succeeds() {
        let models = model_store("gpt-4.1").await;
        let summarizer = Summarizer::new(
            models.clone(),
            aux(models),
            Some(Arc::new(FakeProvider { fail: false })),
            None,
        );
        let outcome = summarizer
            .summarize(Uuid::now_v7(), &[message(0), message(1)])
            .await;
        assert_eq!(outcome.summary, "Concise summary.");
        assert_eq!(outcome.model.as_deref(), Some("gpt-4.1"));
    }

    #[tokio::test]
    async fn summarize_falls_back_when_provider_fails() {
        let models = model_store("gpt-4.1").await;
        let summarizer = Summarizer::new(
            models.clone(),
            aux(models),
            Some(Arc::new(FakeProvider { fail: true })),
            None,
        );
        let outcome = summarizer
            .summarize(Uuid::now_v7(), &[message(0), message(1)])
            .await;
        assert_eq!(outcome.model, None);
        assert!(outcome.summary.contains("2 raw message(s)"));
        assert!(outcome.summary.contains("shadowed"));
    }

    #[tokio::test]
    async fn summarize_falls_back_when_no_provider_configured() {
        let models = model_store("gpt-4.1").await;
        let summarizer = Summarizer::new(models.clone(), aux(models), None, None);
        let outcome = summarizer
            .summarize(Uuid::now_v7(), &[message(0), message(1)])
            .await;
        assert_eq!(outcome.model, None);
        assert!(outcome.summary.contains("2 raw message(s)"));
    }
}
