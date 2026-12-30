//! Offline demo provider: streams a canned reply with no network or API key.
//! Fallback for the `make demo` path when Ollama / an OpenAI-compatible
//! endpoint is not configured. Registered under `base_model_id` prefix `demo:`.

use async_trait::async_trait;
use futures::stream::{self, BoxStream};
use futures::StreamExt;

use super::types::{Delta, ProviderError, ProviderModel, ProviderRequest};
use super::Provider;

/// Stateless provider that yields a scripted, streamed reply.
#[derive(Default)]
pub struct DemoProvider;

impl DemoProvider {
    /// Create a demo provider.
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Provider for DemoProvider {
    fn id(&self) -> &'static str {
        "demo"
    }

    async fn list_models(&self) -> Result<Vec<ProviderModel>, ProviderError> {
        Ok(vec![ProviderModel {
            id: "demo:assistant".into(),
            name: "Demo Assistant (offline)".into(),
        }])
    }

    async fn stream(
        &self,
        _req: ProviderRequest,
    ) -> Result<BoxStream<'static, Result<Delta, ProviderError>>, ProviderError> {
        let chunks = vec![
            Ok(Delta::content("Hello! I'm the offline demo provider. ")),
            Ok(Delta::content("This reply streams locally with no network or API key — ")),
            Ok(Delta::content(
                "a fallback for the demo when Ollama or an OpenAI-compatible endpoint isn't configured.\n\n",
            )),
            Ok(Delta::content(
                "Connect an ACP agent (Claude Code, Codex, …), start Ollama, or set DOKK_OPENAI_BASE_URL to use a real model.",
            )),
            Ok(Delta::finish("stop")),
        ];
        Ok(stream::iter(chunks).boxed())
    }
}
