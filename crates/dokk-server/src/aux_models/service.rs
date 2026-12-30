//! Auxiliary-model routing: per-task preference → declared task default →
//! shared config.
//!
//! x-dokk-note: DSH validates the selected route against the live provider
//! catalog (`isModelInCatalog`) and rejects model-unsupported reasoning
//! efforts (`UNSUPPORTED_REASONING_EFFORT`) before dispatch. The live provider
//! catalog check is a later lane; this wave selects the first listed
//! candidate for `automatic` and persists/returns effort values without
//! per-model support validation.
#![allow(missing_docs, clippy::missing_errors_doc, clippy::too_many_arguments)]

use std::sync::Arc;

use serde_json::Value;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{AuxModelPrefRecord, AuxModelStore, ConfigStore};

use super::types::{
    AuxModelRoute, AuxModelSelection, AuxModelSharedConfig, AuxModelSharedRoute, AuxModelSource,
    AuxModelTarget, AuxModelTask, EFFORT_INHERIT, SHARED_CONFIG_KEY,
};

/// Per-user auxiliary-model routing over the preference store and shared config.
pub struct AuxModelService {
    store: Arc<dyn AuxModelStore>,
    configs: Arc<dyn ConfigStore>,
}

impl AuxModelService {
    #[must_use]
    pub fn new(store: Arc<dyn AuxModelStore>, configs: Arc<dyn ConfigStore>) -> Self {
        Self { store, configs }
    }

    /// Every declared task's effective route, in declaration order.
    pub async fn list(&self, user_id: Uuid) -> Result<Vec<AuxModelRoute>, ServerError> {
        let prefs = self.store.list(user_id).await?;
        let shared = self.shared_config().await?;
        let mut routes = Vec::with_capacity(AuxModelTask::ALL.len());
        for task in AuxModelTask::ALL {
            let pref = prefs.iter().find(|record| record.task == task.as_str());
            let model = match pref {
                Some(record) => stored_model(record)?,
                None => None,
            };
            let effort = pref
                .and_then(|record| record.effort.as_deref())
                .filter(|effort| !effort.trim().is_empty());
            let selection = compute_selection(task, model.as_ref(), effort, &shared, None);
            routes.push(selection.route(task));
        }
        Ok(routes)
    }

    /// Persist one task's override (PUT body semantics), then return the
    /// effective route. A later PUT replaces the whole row: omitted fields
    /// return to the task's declared policy.
    pub async fn set(
        &self,
        user_id: Uuid,
        task: AuxModelTask,
        selection: AuxModelSelection,
    ) -> Result<AuxModelRoute, ServerError> {
        validate_selection(&selection)?;
        let model_route = match &selection.model {
            Some(model) => {
                serde_json::to_value(model).map_err(|e| ServerError::Internal(e.to_string()))?
            }
            None => serde_json::json!({}),
        };
        self.store
            .upsert(
                user_id,
                task.as_str(),
                model_route,
                selection.reasoning_effort.as_deref(),
            )
            .await?;
        let resolved = self.resolve(user_id, task, None).await?;
        Ok(resolved.route(task))
    }

    /// Resolve one task's effective selection. `primary_model` is the current
    /// conversation's provider/model when known; without it, primary-routed
    /// selections stay symbolic (`primary`).
    pub async fn resolve(
        &self,
        user_id: Uuid,
        task: AuxModelTask,
        primary_model: Option<AuxModelTarget>,
    ) -> Result<AuxModelSelection, ServerError> {
        let pref = self.store.get(user_id, task.as_str()).await?;
        let model = match &pref {
            Some(record) => stored_model(record)?,
            None => None,
        };
        let effort = pref
            .as_ref()
            .and_then(|record| record.effort.as_deref())
            .filter(|effort| !effort.trim().is_empty());
        let shared = self.shared_config().await?;
        Ok(compute_selection(
            task,
            model.as_ref(),
            effort,
            &shared,
            primary_model,
        ))
    }

    async fn shared_config(&self) -> Result<AuxModelSharedConfig, ServerError> {
        let Some(row) = self.configs.get(SHARED_CONFIG_KEY).await? else {
            return Ok(AuxModelSharedConfig::default());
        };
        let config: AuxModelSharedConfig = serde_json::from_value(row.value).map_err(|e| {
            ServerError::Internal(format!("invalid {SHARED_CONFIG_KEY} config: {e}"))
        })?;
        let valid_model = match &config.model {
            AuxModelSharedRoute::Automatic => true,
            AuxModelSharedRoute::Exact(target) => target_is_valid(target),
        };
        let valid_candidates = config.candidates.iter().all(target_is_valid);
        let valid_effort = config
            .reasoning_effort
            .as_deref()
            .is_none_or(|effort| !effort.trim().is_empty());
        if valid_model && valid_candidates && valid_effort {
            Ok(config)
        } else {
            Err(ServerError::Internal(format!(
                "{SHARED_CONFIG_KEY} config has an empty model, candidate, or effort"
            )))
        }
    }
}

fn target_is_valid(target: &AuxModelTarget) -> bool {
    !target.provider.trim().is_empty() && !target.model.trim().is_empty()
}

fn validate_selection(selection: &AuxModelSelection) -> Result<(), ServerError> {
    if let Some(AuxModelSource::Exact(target)) = &selection.model {
        if !target_is_valid(target) {
            return Err(ServerError::InvalidRequest(
                "exact aux-model route requires non-empty provider and model".into(),
            ));
        }
    }
    if selection
        .reasoning_effort
        .as_deref()
        .is_some_and(|effort| effort.trim().is_empty())
    {
        return Err(ServerError::InvalidRequest(
            "reasoningEffort must not be empty".into(),
        ));
    }
    Ok(())
}

fn stored_model(record: &AuxModelPrefRecord) -> Result<Option<AuxModelSource>, ServerError> {
    match &record.model_route {
        Value::Null => Ok(None),
        Value::Object(map) if map.is_empty() => Ok(None),
        stored => serde_json::from_value::<AuxModelSource>(stored.clone())
            .map(Some)
            .map_err(|e| {
                ServerError::Internal(format!(
                    "invalid stored aux-model route for {}: {e}",
                    record.task
                ))
            }),
    }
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

fn compute_selection(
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
