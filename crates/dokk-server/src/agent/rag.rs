//! RAG context assembly: resolve a model's knowledge bases, retrieve the top
//! chunks for the user query, and return a context string for injection.

#![allow(missing_docs, clippy::missing_errors_doc)]

use uuid::Uuid;

use crate::app::AppState;
use crate::error::ServerError;
use crate::knowledge::access::retrieval;

/// Assemble a RAG context string for `query` from the model's knowledge bases.
/// Returns `None` when the model has no knowledge, the query is blank, or there
/// are no hits. Never fails the turn on a retrieval miss.
pub async fn build_context(
    state: &AppState,
    model_id: &str,
    query: &str,
) -> Result<Option<String>, ServerError> {
    if query.trim().is_empty() {
        return Ok(None);
    }
    let Some(model) = state.stores.models.get_model(model_id).await? else {
        return Ok(None);
    };
    let Some(knowledge_ids) = knowledge_ids(model.meta.as_ref()) else {
        return Ok(None);
    };
    let hits = retrieval(state).retrieve(&knowledge_ids, query, 4).await?;
    if hits.is_empty() {
        return Ok(None);
    }
    let mut ctx = String::from("Relevant context:\n");
    for hit in hits {
        ctx.push_str(&hit.content);
        ctx.push_str("\n\n");
    }
    Ok(Some(ctx))
}

fn knowledge_ids(meta: Option<&serde_json::Value>) -> Option<Vec<Uuid>> {
    let list = meta?.get("knowledge")?.as_array()?;
    let ids: Vec<Uuid> = list
        .iter()
        .filter_map(|k| k.get("id")?.as_str())
        .filter_map(|s| Uuid::parse_str(s).ok())
        .collect();
    if ids.is_empty() {
        None
    } else {
        Some(ids)
    }
}
