pub mod ollama;
pub mod openai;
pub mod types;

use async_trait::async_trait;
use futures::stream::BoxStream;

pub use ollama::OllamaProvider;
pub use openai::OpenAiProvider;
pub use types::{
    Delta, ProviderError, ProviderMessage, ProviderModel, ProviderRequest, ToolCall, ToolCallDelta,
    ToolSchema, Usage,
};

/// Provider connector seam (server-port plan decision #4).
#[async_trait]
pub trait Provider: Send + Sync {
    fn id(&self) -> &'static str;
    /// # Errors
    /// Returns `ProviderError` on HTTP or parse failures.
    async fn list_models(&self) -> Result<Vec<ProviderModel>, ProviderError>;
    /// # Errors
    /// Returns `ProviderError` on upstream failure; items may carry mid-stream errors.
    async fn stream(
        &self,
        req: ProviderRequest,
    ) -> Result<BoxStream<'static, Result<Delta, ProviderError>>, ProviderError>;
}

/// Resolve provider by `base_model_id`: `ollama:` prefix → Ollama, else `OpenAI`.
#[must_use]
pub fn resolve_provider(
    base_model_id: Option<&str>,
    openai: Option<&std::sync::Arc<dyn Provider>>,
    ollama: Option<&std::sync::Arc<dyn Provider>>,
) -> Option<std::sync::Arc<dyn Provider>> {
    let is_ollama = base_model_id.is_some_and(|bmid| bmid.starts_with("ollama:"));
    if is_ollama {
        ollama.cloned()
    } else {
        openai.cloned()
    }
}
