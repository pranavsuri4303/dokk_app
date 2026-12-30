//! Available-model catalog helpers for aux-model routes: owner-scoped/global
//! visibility, exact-route matching, and per-model reasoning-effort support.
//!
//! The catalog is the owned server's model table, never a provider call. An
//! exact route resolves against an available model's `id`, `base_model_id`, or
//! the provider-prefixed base suffix (`ollama:`/`demo:`/`acp:`); `provider` is
//! carried on the route as a label because the model table has no provider
//! column. Explicit efforts come from `meta.reasoning.efforts` when a model
//! advertises that array, otherwise from provider defaults (`openai`/`ollama`:
//! `low`/`medium`/`high`; `demo`/`acp`: none).
#![allow(missing_docs, clippy::missing_errors_doc)]

use uuid::Uuid;

use crate::error::ServerError;
use crate::store::ModelRecord;

use super::types::{AuxModelTarget, EFFORT_INHERIT, EFFORT_LOWEST};

/// Explicit effort ids assumed for reasoning-capable providers when a model
/// does not advertise its own ordered list.
pub const DEFAULT_REASONING_EFFORTS: [&str; 3] = ["low", "medium", "high"];

/// Provider id derived from `base_model_id`, mirroring completion routing
/// (`ollama:` → Ollama, `demo:` → demo, `acp:` → ACP, else `OpenAI`).
pub(crate) fn provider_of(model: &ModelRecord) -> &'static str {
    let Some(base) = model.base_model_id.as_deref() else {
        return "openai";
    };
    if base.starts_with("ollama:") {
        "ollama"
    } else if base.starts_with("demo:") {
        "demo"
    } else if base.starts_with("acp:") {
        "acp"
    } else {
        "openai"
    }
}

/// Route target naming a concrete available model by its catalog id.
pub(crate) fn target_of(model: &ModelRecord) -> AuxModelTarget {
    AuxModelTarget {
        provider: provider_of(model).to_string(),
        model: model.id.clone(),
    }
}

/// Global models (`user_id` null) plus models the acting user owns.
pub(crate) fn is_available(model: &ModelRecord, user_id: Uuid) -> bool {
    model.user_id.is_none_or(|owner| owner == user_id)
}

/// Filter a model listing down to the acting user's available catalog,
/// preserving the listing order.
pub(crate) fn available_models(models: Vec<ModelRecord>, user_id: Uuid) -> Vec<ModelRecord> {
    models
        .into_iter()
        .filter(|model| is_available(model, user_id))
        .collect()
}

/// Resolve an exact route target against the catalog: model id first, then
/// `base_model_id`, then a provider-prefixed base suffix.
pub(crate) fn find_target<'a>(
    catalog: &'a [ModelRecord],
    target: &AuxModelTarget,
) -> Option<&'a ModelRecord> {
    catalog
        .iter()
        .find(|model| model.id == target.model)
        .or_else(|| {
            catalog
                .iter()
                .find(|model| model.base_model_id.as_deref() == Some(target.model.as_str()))
        })
        .or_else(|| {
            catalog
                .iter()
                .find(|model| prefixed_suffix_matches(model, target))
        })
}

/// Whether `model` is the concrete model a target names (used for the
/// conversation primary, which may sit outside the acting user's catalog).
pub(crate) fn matches_target(model: &ModelRecord, target: &AuxModelTarget) -> bool {
    model.id == target.model
        || model.base_model_id.as_deref() == Some(target.model.as_str())
        || prefixed_suffix_matches(model, target)
}

fn prefixed_suffix_matches(model: &ModelRecord, target: &AuxModelTarget) -> bool {
    model
        .base_model_id
        .as_deref()
        .and_then(|base| base.split_once(':'))
        .is_some_and(|(provider, model_id)| {
            provider == provider_of(model)
                && provider == target.provider
                && model_id == target.model
        })
}

fn advertised_efforts(model: &ModelRecord) -> Option<Vec<String>> {
    let efforts = model
        .meta
        .as_ref()?
        .get("reasoning")?
        .get("efforts")?
        .as_array()?;
    Some(
        efforts
            .iter()
            .filter_map(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|effort| !effort.is_empty())
            .map(str::to_string)
            .collect(),
    )
}

/// Explicit efforts `model` advertises, in ascending preference order:
/// `meta.reasoning.efforts` when that array is present, else provider defaults.
pub(crate) fn supported_efforts(model: &ModelRecord) -> Vec<String> {
    if let Some(efforts) = advertised_efforts(model) {
        return efforts;
    }
    match provider_of(model) {
        "openai" | "ollama" => DEFAULT_REASONING_EFFORTS.map(str::to_string).to_vec(),
        _ => Vec::new(),
    }
}

pub(crate) fn supports_effort(model: &ModelRecord, effort: &str) -> bool {
    supported_efforts(model)
        .iter()
        .any(|advertised| advertised == effort)
}

pub(crate) fn is_policy(effort: &str) -> bool {
    effort == EFFORT_LOWEST || effort == EFFORT_INHERIT
}

pub(crate) fn is_canonical_effort(effort: &str) -> bool {
    DEFAULT_REASONING_EFFORTS.contains(&effort)
}

/// Validate an explicit `reasoningEffort` save. Policies (`lowest`, `inherit`)
/// are always accepted; an explicit id must be advertised by the selected
/// model, or — when no concrete model is known at save time — be canonical.
pub(crate) fn validate_effort(
    effort: &str,
    model: Option<&ModelRecord>,
) -> Result<(), ServerError> {
    if is_policy(effort) {
        return Ok(());
    }
    match model {
        Some(model) if supports_effort(model, effort) => Ok(()),
        Some(model) => Err(ServerError::InvalidRequest(format!(
            "UNSUPPORTED_REASONING_EFFORT: reasoning effort `{effort}` is not supported by model `{}`",
            model.id
        ))),
        None if is_canonical_effort(effort) => Ok(()),
        None => Err(ServerError::InvalidRequest(format!(
            "UNSUPPORTED_REASONING_EFFORT: reasoning effort `{effort}` is not supported"
        ))),
    }
}

pub(crate) fn model_not_found(target: &AuxModelTarget) -> ServerError {
    ServerError::NotFound(format!("aux-model {}/{}", target.provider, target.model))
}
