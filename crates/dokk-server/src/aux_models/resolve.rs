//! Route resolution shared by the HTTP projection and consumers (agent loop,
//! compaction): per-task preference → declared task default → shared config,
//! then a concrete catalog model and validated provider effort with a
//! documented fallback chain.
#![allow(missing_docs, clippy::missing_errors_doc)]

use crate::store::ModelRecord;

use super::catalog::{find_target, matches_target, supported_efforts, target_of};
use super::types::{
    AuxModelSelection, AuxModelSharedConfig, AuxModelSharedRoute, AuxModelSource, AuxModelTarget,
    AuxModelTask, EFFORT_INHERIT, EFFORT_LOWEST,
};

/// Concrete resolution of one auxiliary task for a consumer (agent loop,
/// compaction).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedAuxModel {
    /// Task this resolution was computed for.
    pub task: AuxModelTask,
    /// Effective route; exact over the resolved catalog model when one exists.
    pub model: AuxModelSource,
    /// Effective effort policy or override, mirroring `AuxModelRoute.reasoningEffort`.
    pub reasoning_effort: String,
    /// Concrete `models.id` in the acting user's catalog; `None` only when the
    /// catalog is empty and no conversation primary was supplied.
    pub model_id: Option<String>,
    /// Concrete provider effort id, or `None` when the selected model
    /// advertises no reasoning effort (or no concrete model was found).
    pub effort: Option<String>,
    /// True when the configured route could not be realized and the fallback
    /// chain (conversation primary → first available catalog model) supplied
    /// the concrete model.
    pub used_fallback: bool,
}

/// Project stored preferences onto a route's selection for `list`/`set`
/// responses and the legacy `resolve` helper.
pub(crate) fn compute_selection(
    task: AuxModelTask,
    pref_model: Option<&AuxModelSource>,
    pref_effort: Option<&str>,
    shared: &AuxModelSharedConfig,
    primary_model: Option<AuxModelTarget>,
) -> AuxModelSelection {
    let source = pref_model.cloned().unwrap_or_else(|| task.default_model());
    let inherit_shared = source == AuxModelSource::Auxiliary
        && task.default_effort() == EFFORT_INHERIT
        && pref_effort.is_none();
    let effort = if inherit_shared {
        shared.reasoning_effort.clone()
    } else {
        pref_effort.map(str::to_string)
    };
    let model = route_for_source(source, shared, primary_model);
    AuxModelSelection {
        model: Some(model),
        reasoning_effort: Some(effort.unwrap_or_else(|| task.default_effort().to_string())),
    }
}

/// Resolve one task to a concrete catalog model and provider effort for a
/// consumer. A configured route that is absent from the catalog (deleted or
/// foreign model) falls back to the conversation primary, then to the first
/// available catalog model; an empty catalog and no primary leaves the route
/// symbolic with no `model_id` instead of failing.
pub(crate) fn plan_resolution(
    task: AuxModelTask,
    pref_model: Option<&AuxModelSource>,
    pref_effort: Option<&str>,
    shared: &AuxModelSharedConfig,
    primary: Option<&ModelRecord>,
    catalog: &[ModelRecord],
) -> ResolvedAuxModel {
    let source = pref_model.cloned().unwrap_or_else(|| task.default_model());
    let inherit_shared = source == AuxModelSource::Auxiliary
        && task.default_effort() == EFFORT_INHERIT
        && pref_effort.is_none();
    let reasoning_effort = if inherit_shared {
        shared.reasoning_effort.clone()
    } else {
        pref_effort.map(str::to_string)
    }
    .unwrap_or_else(|| task.default_effort().to_string());

    let primary_target = primary.map(target_of);
    let requested = requested_target(&source, shared, primary_target.as_ref(), catalog);
    let (concrete, used_fallback) = match &requested {
        Some(target) => {
            if let Some(model) = find_target(catalog, target) {
                (Some(model), false)
            } else if let Some(primary) = primary.filter(|model| matches_target(model, target)) {
                (Some(primary), false)
            } else if let Some(primary) = primary {
                (Some(primary), true)
            } else if let Some(model) = catalog.first() {
                (Some(model), true)
            } else {
                (None, true)
            }
        }
        None => match primary.or_else(|| catalog.first()) {
            Some(model) => (Some(model), true),
            None => (None, false),
        },
    };

    let model = concrete.map_or_else(
        || match &requested {
            Some(target) => AuxModelSource::Exact(target.clone()),
            None => match &source {
                AuxModelSource::Primary => AuxModelSource::Primary,
                AuxModelSource::Auxiliary => AuxModelSource::Auxiliary,
                exact @ AuxModelSource::Exact(_) => exact.clone(),
            },
        },
        |model| AuxModelSource::Exact(target_of(model)),
    );
    let effort = concrete.and_then(|model| concrete_effort(task, &reasoning_effort, model, shared));
    let model_id = concrete.map(|model| model.id.clone());
    ResolvedAuxModel {
        task,
        model,
        reasoning_effort,
        model_id,
        effort,
        used_fallback,
    }
}

fn requested_target(
    source: &AuxModelSource,
    shared: &AuxModelSharedConfig,
    primary_target: Option<&AuxModelTarget>,
    catalog: &[ModelRecord],
) -> Option<AuxModelTarget> {
    match source {
        AuxModelSource::Exact(target) => Some(target.clone()),
        AuxModelSource::Primary => primary_target.cloned(),
        AuxModelSource::Auxiliary => match &shared.model {
            AuxModelSharedRoute::Exact(target) => Some(target.clone()),
            AuxModelSharedRoute::Automatic => shared
                .candidates
                .iter()
                .find(|candidate| find_target(catalog, candidate).is_some())
                .or_else(|| shared.candidates.first())
                .cloned()
                .or_else(|| primary_target.cloned()),
        },
    }
}

fn concrete_effort(
    task: AuxModelTask,
    reasoning_effort: &str,
    model: &ModelRecord,
    shared: &AuxModelSharedConfig,
) -> Option<String> {
    let supported = supported_efforts(model);
    if reasoning_effort == EFFORT_LOWEST {
        return supported.first().cloned();
    }
    if reasoning_effort == EFFORT_INHERIT {
        return shared_effort(shared, &supported);
    }
    if supported.iter().any(|effort| effort == reasoning_effort) {
        return Some(reasoning_effort.to_string());
    }
    match task.default_effort() {
        EFFORT_LOWEST => supported.first().cloned(),
        _ => shared_effort(shared, &supported),
    }
}

fn shared_effort(shared: &AuxModelSharedConfig, supported: &[String]) -> Option<String> {
    shared
        .reasoning_effort
        .as_deref()
        .map(str::trim)
        .filter(|effort| !effort.is_empty())
        .filter(|effort| supported.iter().any(|advertised| advertised == effort))
        .map(str::to_string)
}

fn primary_route(primary_model: Option<AuxModelTarget>) -> AuxModelSource {
    primary_model.map_or(AuxModelSource::Primary, AuxModelSource::Exact)
}

fn route_for_source(
    source: AuxModelSource,
    shared: &AuxModelSharedConfig,
    primary_model: Option<AuxModelTarget>,
) -> AuxModelSource {
    match source {
        AuxModelSource::Primary => primary_route(primary_model),
        AuxModelSource::Auxiliary => match &shared.model {
            AuxModelSharedRoute::Exact(target) => AuxModelSource::Exact(target.clone()),
            AuxModelSharedRoute::Automatic => shared.candidates.first().map_or_else(
                || primary_route(primary_model),
                |candidate| AuxModelSource::Exact(candidate.clone()),
            ),
        },
        exact @ AuxModelSource::Exact(_) => exact,
    }
}
