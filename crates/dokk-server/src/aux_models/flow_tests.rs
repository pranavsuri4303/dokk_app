//! Aux-models service flow tests (mock stores; no network).
#![allow(missing_docs, clippy::assert_is_empty)]

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use chrono::Utc;
    use serde_json::json;
    use uuid::Uuid;

    use crate::error::ServerError;
    use crate::infra::{MockAuxModelStore, MockConfigStore, MockModelStore};
    use crate::store::ModelRecord;

    use super::super::service::AuxModelService;
    use super::super::types::{
        AuxModelRoute, AuxModelSelection, AuxModelSource, AuxModelTarget, AuxModelTask,
        EFFORT_INHERIT, EFFORT_LOWEST, SHARED_CONFIG_KEY,
    };

    fn catalog_model(id: &str) -> ModelRecord {
        let now = Utc::now();
        ModelRecord {
            id: id.into(),
            user_id: None,
            base_model_id: None,
            name: id.into(),
            meta: None,
            params: None,
            is_active: true,
            created_at: now,
            updated_at: now,
        }
    }

    async fn service() -> (AuxModelService, Arc<MockConfigStore>) {
        let store = Arc::new(MockAuxModelStore::default());
        let configs = Arc::new(MockConfigStore::default());
        let models = Arc::new(MockModelStore::default());
        for id in ["claude-haiku", "gpt-4.1-mini", "gpt-4.1", "deepseek-flash"] {
            models.insert(catalog_model(id)).await;
        }
        (
            AuxModelService::with_catalog(store, configs.clone(), models),
            configs,
        )
    }

    fn exact(provider: &str, model: &str) -> AuxModelSource {
        AuxModelSource::Exact(AuxModelTarget {
            provider: provider.into(),
            model: model.into(),
        })
    }

    fn conversation(provider: &str, model: &str) -> AuxModelTarget {
        AuxModelTarget {
            provider: provider.into(),
            model: model.into(),
        }
    }

    fn route(task: AuxModelTask, model: AuxModelSource, effort: &str) -> AuxModelRoute {
        AuxModelRoute {
            task,
            model,
            reasoning_effort: effort.into(),
        }
    }

    #[tokio::test]
    async fn set_pref_then_resolve_then_override() {
        let (svc, _configs) = service().await;
        let user = Uuid::now_v7();
        let primary = conversation("openai", "gpt-4.1");
        let task = AuxModelTask::SessionTitle;

        // Declared default: titles follow the shared auxiliary model (none
        // configured -> conversation primary) at the lowest supported effort.
        let baseline = svc
            .resolve(user, task, Some(primary.clone()))
            .await
            .unwrap();
        assert_eq!(baseline.model, Some(AuxModelSource::Exact(primary.clone())));
        assert_eq!(baseline.reasoning_effort.as_deref(), Some(EFFORT_LOWEST));
        let symbolic = svc.resolve(user, task, None).await.unwrap();
        assert_eq!(symbolic.model, Some(AuxModelSource::Primary));

        // Set an exact route + effort for the task.
        let selection = AuxModelSelection {
            model: Some(exact("anthropic", "claude-haiku")),
            reasoning_effort: Some("high".into()),
        };
        let set = svc.set(user, task, selection).await.unwrap();
        assert_eq!(set, route(task, exact("anthropic", "claude-haiku"), "high"));
        let resolved = svc
            .resolve(user, task, Some(primary.clone()))
            .await
            .unwrap();
        assert_eq!(resolved.model, Some(exact("anthropic", "claude-haiku")));
        assert_eq!(resolved.reasoning_effort.as_deref(), Some("high"));
        assert_eq!(resolved.route(task), set);
        assert_eq!(svc.list(user).await.unwrap()[0], set);

        // A later PUT replaces the row: follow primary, drop the explicit effort.
        let overridden = svc
            .set(
                user,
                task,
                AuxModelSelection {
                    model: Some(AuxModelSource::Primary),
                    reasoning_effort: None,
                },
            )
            .await
            .unwrap();
        assert_eq!(
            overridden,
            route(task, AuxModelSource::Primary, EFFORT_LOWEST)
        );
        let resolved = svc
            .resolve(user, task, Some(primary.clone()))
            .await
            .unwrap();
        assert_eq!(resolved.model, Some(exact("openai", "gpt-4.1")));
        assert_eq!(resolved.reasoning_effort.as_deref(), Some(EFFORT_LOWEST));

        // Clearing both fields returns to the declared default (shared auxiliary).
        let cleared = svc
            .set(user, task, AuxModelSelection::default())
            .await
            .unwrap();
        assert_eq!(cleared, route(task, AuxModelSource::Primary, EFFORT_LOWEST));
        let resolved = svc.resolve(user, task, Some(primary)).await.unwrap();
        assert_eq!(resolved.model, Some(exact("openai", "gpt-4.1")));
    }

    #[tokio::test]
    async fn shared_config_resolves_auxiliary_tasks_and_inherits_effort() {
        let (svc, configs) = service().await;
        let user = Uuid::now_v7();
        let primary = conversation("openai", "gpt-4.1");

        configs.insert(
            SHARED_CONFIG_KEY,
            json!({
                "model": "automatic",
                "reasoningEffort": "medium",
                "candidates": [
                    {"provider": "deepseek-account", "model": "deepseek-flash"},
                    {"provider": "deepseek-official", "model": "deepseek-flash"},
                ],
            }),
        );

        // Automatic picks the first listed candidate until the live catalog
        // lane can check provider listings; timeline-report inherits the
        // shared effort.
        let report = svc
            .resolve(user, AuxModelTask::TimelineReport, Some(primary.clone()))
            .await
            .unwrap();
        assert_eq!(
            report.model,
            Some(exact("deepseek-account", "deepseek-flash"))
        );
        assert_eq!(report.reasoning_effort.as_deref(), Some("medium"));

        // session-title follows the auxiliary model too, but `lowest` ignores
        // the shared effort.
        let title = svc
            .resolve(user, AuxModelTask::SessionTitle, Some(primary.clone()))
            .await
            .unwrap();
        assert_eq!(
            title.model,
            Some(exact("deepseek-account", "deepseek-flash"))
        );
        assert_eq!(title.reasoning_effort.as_deref(), Some(EFFORT_LOWEST));

        // auto-review defaults to the primary model; `inherit` only adopts the
        // shared effort while following the auxiliary model.
        let review = svc
            .resolve(user, AuxModelTask::AutoReview, Some(primary.clone()))
            .await
            .unwrap();
        assert_eq!(review.model, Some(AuxModelSource::Exact(primary.clone())));
        assert_eq!(review.reasoning_effort.as_deref(), Some(EFFORT_INHERIT));

        // An explicit task effort applies even over the shared model, and the
        // returned route reflects it.
        let set = svc
            .set(
                user,
                AuxModelTask::Translation,
                AuxModelSelection {
                    model: None,
                    reasoning_effort: Some("high".into()),
                },
            )
            .await
            .unwrap();
        assert_eq!(
            set,
            route(
                AuxModelTask::Translation,
                exact("deepseek-account", "deepseek-flash"),
                "high"
            )
        );
        let translation = svc
            .resolve(user, AuxModelTask::Translation, None)
            .await
            .unwrap();
        assert_eq!(translation.model, Some(set.model));
        assert_eq!(translation.reasoning_effort.as_deref(), Some("high"));

        // An exact per-task route overrides the shared route; `inherit` no
        // longer adopts the shared effort because the source is not auxiliary.
        svc.set(
            user,
            AuxModelTask::TimelineReport,
            AuxModelSelection {
                model: Some(exact("openai", "gpt-4.1-mini")),
                reasoning_effort: None,
            },
        )
        .await
        .unwrap();
        let pinned = svc
            .resolve(user, AuxModelTask::TimelineReport, Some(primary))
            .await
            .unwrap();
        assert_eq!(pinned.model, Some(exact("openai", "gpt-4.1-mini")));
        assert_eq!(pinned.reasoning_effort.as_deref(), Some(EFFORT_INHERIT));
    }

    #[tokio::test]
    async fn shared_exact_route_and_automatic_primary_fallback() {
        let (svc, configs) = service().await;
        let user = Uuid::now_v7();
        let primary = conversation("openai", "gpt-4.1");

        // No shared config: automatic has no candidates -> conversation primary.
        let fallback = svc
            .resolve(user, AuxModelTask::SessionTitle, Some(primary.clone()))
            .await
            .unwrap();
        assert_eq!(fallback.model, Some(exact("openai", "gpt-4.1")));

        configs.insert(
            SHARED_CONFIG_KEY,
            json!({"model": {"provider": "anthropic", "model": "claude-haiku"}}),
        );
        let shared_exact = svc
            .resolve(user, AuxModelTask::SessionTitle, Some(primary.clone()))
            .await
            .unwrap();
        assert_eq!(shared_exact.model, Some(exact("anthropic", "claude-haiku")));
        assert_eq!(
            shared_exact.reasoning_effort.as_deref(),
            Some(EFFORT_LOWEST)
        );

        // Automatic with an empty candidate list falls back to primary.
        configs.insert(
            SHARED_CONFIG_KEY,
            json!({"model": "automatic", "candidates": []}),
        );
        let no_candidate = svc
            .resolve(user, AuxModelTask::Translation, Some(primary))
            .await
            .unwrap();
        assert_eq!(no_candidate.model, Some(exact("openai", "gpt-4.1")));
    }

    #[tokio::test]
    async fn list_declaration_order_and_user_isolation() {
        let (svc, _configs) = service().await;
        let owner = Uuid::now_v7();
        let other = Uuid::now_v7();
        let pinned = exact("openai", "gpt-4.1-mini");

        svc.set(
            owner,
            AuxModelTask::Compaction,
            AuxModelSelection {
                model: Some(pinned.clone()),
                reasoning_effort: Some("low".into()),
            },
        )
        .await
        .unwrap();

        let listed = svc.list(owner).await.unwrap();
        assert_eq!(
            listed.iter().map(|entry| entry.task).collect::<Vec<_>>(),
            AuxModelTask::ALL.to_vec()
        );
        assert_eq!(
            listed[0],
            route(
                AuxModelTask::SessionTitle,
                AuxModelSource::Primary,
                EFFORT_LOWEST
            )
        );
        assert_eq!(
            listed[1],
            route(
                AuxModelTask::TimelineReport,
                AuxModelSource::Primary,
                EFFORT_INHERIT
            )
        );
        assert_eq!(
            listed[2],
            route(
                AuxModelTask::Translation,
                AuxModelSource::Primary,
                EFFORT_LOWEST
            )
        );
        assert_eq!(
            listed[3],
            route(
                AuxModelTask::AutoReview,
                AuxModelSource::Primary,
                EFFORT_INHERIT
            )
        );
        assert_eq!(listed[4], route(AuxModelTask::Compaction, pinned, "low"));

        // Another user sees the declared default, not the owner's override.
        let other_list = svc.list(other).await.unwrap();
        assert_eq!(
            other_list[4],
            route(
                AuxModelTask::Compaction,
                AuxModelSource::Primary,
                EFFORT_INHERIT
            )
        );
        let other_resolved = svc
            .resolve(
                other,
                AuxModelTask::Compaction,
                Some(conversation("openai", "gpt-4.1")),
            )
            .await
            .unwrap();
        assert_eq!(other_resolved.model, Some(exact("openai", "gpt-4.1")));
    }

    #[tokio::test]
    async fn invalid_overrides_are_rejected_and_bad_shared_config_surfaces() {
        let (svc, configs) = service().await;
        let user = Uuid::now_v7();

        let empty_provider = AuxModelSelection {
            model: Some(exact(" ", "gpt-4.1")),
            reasoning_effort: None,
        };
        assert!(matches!(
            svc.set(user, AuxModelTask::SessionTitle, empty_provider)
                .await
                .unwrap_err(),
            ServerError::InvalidRequest(_)
        ));
        let empty_effort = AuxModelSelection {
            model: None,
            reasoning_effort: Some("  ".into()),
        };
        assert!(matches!(
            svc.set(user, AuxModelTask::Translation, empty_effort)
                .await
                .unwrap_err(),
            ServerError::InvalidRequest(_)
        ));

        // Rejected PUTs leave no stored preference behind.
        assert_eq!(
            svc.list(user).await.unwrap()[0],
            route(
                AuxModelTask::SessionTitle,
                AuxModelSource::Primary,
                EFFORT_LOWEST
            )
        );

        assert_eq!(
            "bogus".parse::<AuxModelTask>().unwrap_err(),
            "unknown auxiliary task `bogus`"
        );
        assert_eq!(
            "auto-review".parse::<AuxModelTask>().unwrap(),
            AuxModelTask::AutoReview
        );

        // Malformed shared config surfaces as an internal error instead of
        // silently routing to an empty exact target.
        configs.insert(
            SHARED_CONFIG_KEY,
            json!({"model": {"provider": "", "model": "x"}}),
        );
        let err = svc
            .resolve(user, AuxModelTask::SessionTitle, None)
            .await
            .unwrap_err();
        assert!(matches!(err, ServerError::Internal(_)));
    }

    #[test]
    fn wire_dtos_emit_camel_case() {
        let symbolic = AuxModelRoute {
            task: AuxModelTask::SessionTitle,
            model: AuxModelSource::Auxiliary,
            reasoning_effort: EFFORT_LOWEST.into(),
        };
        assert_eq!(
            serde_json::to_value(&symbolic).unwrap(),
            json!({
                "task": "session-title",
                "model": "auxiliary",
                "reasoningEffort": "lowest",
            })
        );

        let pinned = AuxModelRoute {
            task: AuxModelTask::AutoReview,
            model: exact("openai", "gpt-4.1"),
            reasoning_effort: "high".into(),
        };
        assert_eq!(
            serde_json::to_value(&pinned).unwrap(),
            json!({
                "task": "auto-review",
                "model": {"provider": "openai", "model": "gpt-4.1"},
                "reasoningEffort": "high",
            })
        );

        let selection: AuxModelSelection =
            serde_json::from_value(json!({"model": "primary", "reasoningEffort": "medium"}))
                .unwrap();
        assert_eq!(selection.model, Some(AuxModelSource::Primary));
        assert_eq!(selection.reasoning_effort.as_deref(), Some("medium"));
        assert_eq!(
            serde_json::to_value(&selection).unwrap(),
            json!({"model": "primary", "reasoningEffort": "medium"})
        );
        assert_eq!(
            serde_json::to_value(AuxModelSelection::default()).unwrap(),
            json!({})
        );
    }

    #[tokio::test]
    async fn http_aux_model_preferences_require_bearer_auth() {
        use axum::http::StatusCode;

        use crate::auth::flow_tests::{api_key, bearer_req, body_json, harness, send};

        let h = harness();
        let user = Uuid::now_v7();
        let key = api_key(&h, user).await;
        let saved = send(
            &h.app,
            bearer_req(
                "PUT",
                "/api/v1/aux-models/session-title",
                &key,
                Some(json!({"model":"primary","reasoningEffort":"low"})),
            ),
        )
        .await;
        assert_eq!(saved.status(), StatusCode::OK);
        assert_eq!(body_json(saved).await["task"], "session-title");

        let listed = send(&h.app, bearer_req("GET", "/api/v1/aux-models", &key, None)).await;
        assert_eq!(listed.status(), StatusCode::OK);
        assert_eq!(body_json(listed).await.as_array().unwrap().len(), 5);
    }
}
