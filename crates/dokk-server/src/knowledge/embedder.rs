#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::json;

use crate::error::ServerError;
use crate::store::knowledge_chunks::EMBEDDING_DIM;

/// Ollama default endpoint; the project already uses local Ollama as a provider.
pub const DEFAULT_OLLAMA_URL: &str = "http://localhost:11434";
/// Vendor default embedding model is `sentence-transformers/all-MiniLM-L6-v2`
/// (`config.py:1041`); Ollama publishes it as `all-minilm` (384-dim).
pub const DEFAULT_EMBED_MODEL: &str = "all-minilm";

/// Swappable embedding port (Ollama HTTP now; a local ONNX/fastembed adapter can
/// implement the same trait later without touching callers).
#[async_trait]
pub trait Embedder: Send + Sync {
    /// One 384-dim vector per input text, in order.
    async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, ServerError>;
}

pub struct OllamaEmbedder {
    client: reqwest::Client,
    base_url: String,
    model: String,
}

impl OllamaEmbedder {
    #[must_use]
    pub fn new(base_url: impl Into<String>, model: impl Into<String>) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            client,
            base_url: base_url.into(),
            model: model.into(),
        }
    }

    /// `DOKK_EMBEDDING_URL` / `DOKK_EMBEDDING_MODEL` override the Ollama defaults.
    #[must_use]
    pub fn from_env() -> Self {
        let base_url =
            std::env::var("DOKK_EMBEDDING_URL").unwrap_or_else(|_| DEFAULT_OLLAMA_URL.to_string());
        let model = std::env::var("DOKK_EMBEDDING_MODEL")
            .unwrap_or_else(|_| DEFAULT_EMBED_MODEL.to_string());
        Self::new(base_url, model)
    }
}

#[derive(Deserialize)]
struct OllamaEmbedResponse {
    embeddings: Vec<Vec<f32>>,
}

pub(crate) fn validate_embeddings(
    embeddings: Vec<Vec<f32>>,
    expected: usize,
) -> Result<Vec<Vec<f32>>, ServerError> {
    if embeddings.len() != expected {
        return Err(ServerError::Downstream(format!(
            "embedding count mismatch: expected {expected}, got {}",
            embeddings.len()
        )));
    }
    if let Some(bad) = embeddings.iter().find(|e| e.len() != EMBEDDING_DIM) {
        return Err(ServerError::Downstream(format!(
            "embedding dimension mismatch: expected {EMBEDDING_DIM}, got {}",
            bad.len()
        )));
    }
    Ok(embeddings)
}

#[async_trait]
impl Embedder for OllamaEmbedder {
    async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, ServerError> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }
        let endpoint = format!("{}/api/embed", self.base_url.trim_end_matches('/'));
        let body = json!({ "model": self.model, "input": texts });
        let response = self
            .client
            .post(&endpoint)
            .json(&body)
            .send()
            .await
            .map_err(|e| ServerError::Downstream(format!("embedding request failed: {e}")))?;
        if !response.status().is_success() {
            return Err(ServerError::Downstream(format!(
                "embedding request failed with status {}",
                response.status()
            )));
        }
        let parsed: OllamaEmbedResponse = response
            .json()
            .await
            .map_err(|e| ServerError::Downstream(format!("invalid embedding response: {e}")))?;
        validate_embeddings(parsed.embeddings, texts.len())
    }
}

/// Process-wide embedder; tests install a deterministic implementation once.
#[must_use]
pub fn default_embedder() -> Arc<dyn Embedder> {
    #[cfg(test)]
    if let Some(e) = TEST_EMBEDDER.get() {
        return e.clone();
    }
    Arc::new(OllamaEmbedder::from_env())
}

#[cfg(test)]
static TEST_EMBEDDER: std::sync::OnceLock<Arc<dyn Embedder>> = std::sync::OnceLock::new();

#[cfg(test)]
pub(crate) fn install_test_embedder(embedder: Arc<dyn Embedder>) {
    let _ = TEST_EMBEDDER.set(embedder);
}

#[cfg(test)]
#[derive(Default)]
pub(crate) struct DeterministicEmbedder;

#[cfg(test)]
fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Bag-of-words hashed into 384 dims: shared tokens → higher cosine score.
#[cfg(test)]
#[must_use]
pub(crate) fn embed_text(text: &str) -> Vec<f32> {
    let mut vector = vec![0.0_f32; EMBEDDING_DIM];
    for token in text.split(|c: char| !c.is_alphanumeric()) {
        if token.is_empty() {
            continue;
        }
        let lower = token.to_lowercase();
        let bucket = usize::try_from(fnv1a(lower.as_bytes())).unwrap_or(0) % EMBEDDING_DIM;
        vector[bucket] += 1.0;
    }
    if vector.iter().all(|x| *x == 0.0) {
        vector[0] = 1.0;
    }
    vector
}

#[cfg(test)]
#[async_trait]
impl Embedder for DeterministicEmbedder {
    async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, ServerError> {
        Ok(texts.iter().map(|t| embed_text(t)).collect())
    }
}
