//! Shared fixtures for aux-model catalog and service tests.
#![allow(missing_docs)]

use std::sync::Arc;

use chrono::Utc;
use uuid::Uuid;

use crate::infra::{MockAuxModelStore, MockConfigStore, MockModelStore};
use crate::store::ModelRecord;

use super::service::AuxModelService;
use super::types::{
    AuxModelSelection, AuxModelSharedConfig, AuxModelSharedRoute, AuxModelSource, AuxModelTarget,
};

pub(crate) fn model(
    id: &str,
    user: Option<Uuid>,
    base: Option<&str>,
    meta: Option<serde_json::Value>,
) -> ModelRecord {
    let now = Utc::now();
    ModelRecord {
        id: id.into(),
        user_id: user,
        base_model_id: base.map(str::to_string),
        name: id.into(),
        meta,
        params: None,
        is_active: true,
        created_at: now,
        updated_at: now,
    }
}

pub(crate) fn exact(provider: &str, model: &str) -> AuxModelSource {
    AuxModelSource::Exact(AuxModelTarget {
        provider: provider.into(),
        model: model.into(),
    })
}

pub(crate) fn selection(provider: &str, model: &str, effort: Option<&str>) -> AuxModelSelection {
    AuxModelSelection {
        model: Some(exact(provider, model)),
        reasoning_effort: effort.map(str::to_string),
    }
}

pub(crate) fn shared_automatic(candidates: &[(&str, &str)]) -> AuxModelSharedConfig {
    AuxModelSharedConfig {
        model: AuxModelSharedRoute::Automatic,
        reasoning_effort: None,
        candidates: candidates
            .iter()
            .map(|(provider, model)| AuxModelTarget {
                provider: (*provider).into(),
                model: (*model).into(),
            })
            .collect(),
    }
}

pub(crate) struct Fixture {
    pub(crate) service: AuxModelService,
    pub(crate) configs: Arc<MockConfigStore>,
    pub(crate) models: Arc<MockModelStore>,
}

pub(crate) fn fixture() -> Fixture {
    let store = Arc::new(MockAuxModelStore::default());
    let configs = Arc::new(MockConfigStore::default());
    let models = Arc::new(MockModelStore::default());
    Fixture {
        service: AuxModelService::with_catalog(store, configs.clone(), models.clone()),
        configs,
        models,
    }
}
