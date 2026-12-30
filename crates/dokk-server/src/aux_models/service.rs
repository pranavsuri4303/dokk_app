//! Auxiliary-model routing service: per-task preference → declared task
//! default → shared config, with local model-catalog validation on save and a
//! concrete `resolve_route` helper for the agent loop and compaction.
//!
//! Catalog validation is local (no provider call, no network): an exact route
//! must name a model in the acting user's available catalog (global models
//! plus models the user owns); explicit reasoning efforts must be advertised
//! by the selected model (`meta.reasoning.efforts`, else provider defaults);
//! `lowest` and `inherit` are always valid policies.
#![allow(missing_docs, clippy::missing_errors_doc, clippy::too_many_arguments)]

use std::sync::Arc;

use serde_json::Value;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{AuxModelPrefRecord, AuxModelStore, ConfigStore, ModelRecord, ModelStore};

use super::catalog::{available_models, find_target, model_not_found, validate_effort};
use super::resolve::{compute_selection, plan_resolution, ResolvedAuxModel};
use super::types::{
    AuxModelRoute, AuxModelSelection, AuxModelSharedConfig, AuxModelSharedRoute, AuxModelSource,
    AuxModelTarget, AuxModelTask, SHARED_CONFIG_KEY,
};

/// Per-user auxiliary-model routing over the preference store, shared config,
/// and the owned model catalog.
pub struct AuxModelService {
    store: Arc<dyn AuxModelStore>,
    configs: Arc<dyn ConfigStore>,
    models: Arc<dyn ModelStore>,
}

impl AuxModelService {
    /// Routing service over the owned model catalog: catalog validation on
    /// `set` and concrete catalog resolution in `resolve_route`.
    #[must_use]
    pub fn with_catalog(
        store: Arc<dyn AuxModelStore>,
        configs: Arc<dyn ConfigStore>,
        models: Arc<dyn ModelStore>,
    ) -> Self {
        Self {
            store,
            configs,
            models,
        }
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
    /// return to the task's declared policy. Exact routes and explicit efforts
    /// are validated against the acting user's model catalog before saving.
    pub async fn set(
        &self,
        user_id: Uuid,
        task: AuxModelTask,
        selection: AuxModelSelection,
    ) -> Result<AuxModelRoute, ServerError> {
        validate_selection(&selection)?;
        self.validate_catalog(user_id, task, &selection).await?;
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

    /// Resolve one task for a consumer (agent loop, compaction): effective
    /// route, effort policy, concrete catalog `model_id`, concrete provider
    /// `effort`, and whether the fallback chain supplied the model.
    ///
    /// Never fails for an absent route or a catalog miss: the configured
    /// target is resolved against the user's available catalog (global models
    /// plus owned models), then the conversation `primary` model, then the
    /// first available catalog model. `model_id` is `None` only when the
    /// catalog is empty and no `primary` was supplied.
    ///
    /// # Errors
    /// Returns `ServerError` only when a backing store read fails.
    pub async fn resolve_route(
        &self,
        user_id: Uuid,
        task: AuxModelTask,
        primary: Option<&ModelRecord>,
    ) -> Result<ResolvedAuxModel, ServerError> {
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
        let catalog = self.available_catalog(user_id).await?;
        Ok(plan_resolution(
            task,
            model.as_ref(),
            effort,
            &shared,
            primary,
            &catalog,
        ))
    }

    async fn validate_catalog(
        &self,
        user_id: Uuid,
        task: AuxModelTask,
        selection: &AuxModelSelection,
    ) -> Result<(), ServerError> {
        if let Some(AuxModelSource::Exact(target)) = &selection.model {
            let catalog = self.available_catalog(user_id).await?;
            let model = find_target(&catalog, target).ok_or_else(|| model_not_found(target))?;
            if let Some(effort) = selection.reasoning_effort.as_deref() {
                validate_effort(effort, Some(model))?;
            }
            return Ok(());
        }
        let Some(effort) = selection.reasoning_effort.as_deref() else {
            return Ok(());
        };
        let source = selection
            .model
            .clone()
            .unwrap_or_else(|| task.default_model());
        let model = if source == AuxModelSource::Auxiliary {
            let shared = self.shared_config().await?;
            let catalog = self.available_catalog(user_id).await?;
            let candidate = match &shared.model {
                AuxModelSharedRoute::Exact(target) => Some(target.clone()),
                AuxModelSharedRoute::Automatic => shared
                    .candidates
                    .iter()
                    .find(|candidate| find_target(&catalog, candidate).is_some())
                    .or_else(|| shared.candidates.first())
                    .cloned(),
            };
            candidate.and_then(|target| find_target(&catalog, &target).cloned())
        } else {
            None
        };
        validate_effort(effort, model.as_ref())
    }

    async fn available_catalog(&self, user_id: Uuid) -> Result<Vec<ModelRecord>, ServerError> {
        Ok(available_models(self.models.list_models().await?, user_id))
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
