//! Service + route tests for aux-model catalog validation, effort policy, and
//! concrete route resolution (mock stores; no network).
#![allow(
    missing_docs,
    clippy::assert_is_empty,
    clippy::too_many_lines,
    clippy::doc_markdown
)]

#[cfg(test)]
mod tests {
    use serde_json::json;
    use uuid::Uuid;

    use crate::error::ServerError;
    use crate::store::ModelStore;

    use super::super::catalog_test_support::{exact, fixture, model, selection};
    use super::super::types::{
        AuxModelRoute, AuxModelSelection, AuxModelSource, AuxModelTask, EFFORT_INHERIT,
        EFFORT_LOWEST, SHARED_CONFIG_KEY,
    };

    #[tokio::test]
    async fn set_validates_catalog_ownership_and_unknown_models() {
        let f = fixture();
        let owner = Uuid::now_v7();
        f.models
            .insert(model("global-model", None, None, None))
            .await;
        f.models
            .insert(model("owned-model", Some(owner), Some("ollama:qwen"), None))
            .await;
        f.models
            .insert(model("other-model", Some(Uuid::now_v7()), None, None))
            .await;

        assert!(f
            .service
            .set(
                owner,
                AuxModelTask::SessionTitle,
                selection("openai", "global-model", None)
            )
            .await
            .is_ok());
        assert!(f
            .service
            .set(
                owner,
                AuxModelTask::SessionTitle,
                selection("ollama", "qwen", None)
            )
            .await
            .is_ok());

        for (provider, model) in [("openai", "other-model"), ("openai", "missing-model")] {
            let err = f
                .service
                .set(
                    owner,
                    AuxModelTask::SessionTitle,
                    selection(provider, model, None),
                )
                .await
                .unwrap_err();
            assert!(matches!(&err, ServerError::NotFound(_)), "{err}");
        }

        // Rejected saves leave the previous route untouched.
        let listed = f.service.list(owner).await.unwrap();
        assert_eq!(listed[0].model, exact("ollama", "qwen"));
    }

    #[tokio::test]
    async fn set_validates_effort_per_model_or_canonical_set() {
        let f = fixture();
        let user = Uuid::now_v7();
        f.models.insert(model("gpt-model", None, None, None)).await;
        f.models
            .insert(model("demo-model", None, Some("demo:assistant"), None))
            .await;
        f.models
            .insert(model(
                "advertised",
                None,
                None,
                Some(json!({"reasoning": {"efforts": ["low", "high"]}})),
            ))
            .await;

        // Exact routes validate effort per selected model.
        assert!(f
            .service
            .set(
                user,
                AuxModelTask::SessionTitle,
                selection("openai", "gpt-model", Some("medium"))
            )
            .await
            .is_ok());
        assert!(f
            .service
            .set(
                user,
                AuxModelTask::Translation,
                selection("openai", "advertised", Some("high"))
            )
            .await
            .is_ok());
        let err = f
            .service
            .set(
                user,
                AuxModelTask::Translation,
                selection("openai", "advertised", Some("medium")),
            )
            .await
            .unwrap_err();
        assert!(matches!(&err, ServerError::InvalidRequest(_)));
        assert!(err.to_string().contains("UNSUPPORTED_REASONING_EFFORT"));
        let err = f
            .service
            .set(
                user,
                AuxModelTask::Translation,
                selection("demo", "demo-model", Some("low")),
            )
            .await
            .unwrap_err();
        assert!(matches!(&err, ServerError::InvalidRequest(_)));

        // Policies are always accepted, even for models with no effort support.
        for policy in [EFFORT_LOWEST, EFFORT_INHERIT] {
            assert!(f
                .service
                .set(
                    user,
                    AuxModelTask::Translation,
                    selection("demo", "demo-model", Some(policy))
                )
                .await
                .is_ok());
        }

        // Symbolic routes fall back to the canonical set at save time.
        let symbolic_bad = AuxModelSelection {
            model: Some(AuxModelSource::Primary),
            reasoning_effort: Some("major".into()),
        };
        assert!(matches!(
            f.service
                .set(user, AuxModelTask::AutoReview, symbolic_bad)
                .await
                .unwrap_err(),
            ServerError::InvalidRequest(_)
        ));
        let symbolic_ok = AuxModelSelection {
            model: Some(AuxModelSource::Primary),
            reasoning_effort: Some("high".into()),
        };
        assert!(f
            .service
            .set(user, AuxModelTask::AutoReview, symbolic_ok)
            .await
            .is_ok());

        // Auxiliary routes validate against the deterministically known shared target.
        f.configs.insert(
        SHARED_CONFIG_KEY,
        json!({"model": "automatic", "candidates": [{"provider": "openai", "model": "gpt-model"}]}),
    );
        let auxiliary_bad = AuxModelSelection {
            model: Some(AuxModelSource::Auxiliary),
            reasoning_effort: Some("extreme".into()),
        };
        assert!(f
            .service
            .set(user, AuxModelTask::Translation, auxiliary_bad)
            .await
            .is_err());
        let auxiliary_ok = AuxModelSelection {
            model: Some(AuxModelSource::Auxiliary),
            reasoning_effort: Some("high".into()),
        };
        assert!(f
            .service
            .set(user, AuxModelTask::Translation, auxiliary_ok)
            .await
            .is_ok());
    }

    #[tokio::test]
    async fn resolve_route_returns_concrete_model_id_and_effort() {
        let f = fixture();
        let user = Uuid::now_v7();
        let primary = model("conversation-model", Some(user), Some("gpt-4.1"), None);
        f.models.insert(model("gpt-4.1", None, None, None)).await;

        // Session title default: auxiliary, no shared config -> documented catalog fallback.
        let title = f
            .service
            .resolve_route(user, AuxModelTask::SessionTitle, None)
            .await
            .unwrap();
        assert_eq!(title.task, AuxModelTask::SessionTitle);
        assert_eq!(title.model_id.as_deref(), Some("gpt-4.1"));
        assert_eq!(title.model, exact("openai", "gpt-4.1"));
        assert_eq!(title.reasoning_effort, EFFORT_LOWEST);
        assert_eq!(title.effort.as_deref(), Some("low"));
        assert!(title.used_fallback);

        // Primary-routed task with a conversation model resolves to that model.
        let review = f
            .service
            .resolve_route(user, AuxModelTask::AutoReview, Some(&primary))
            .await
            .unwrap();
        assert_eq!(review.model_id.as_deref(), Some("conversation-model"));
        assert!(!review.used_fallback);
        assert_eq!(review.reasoning_effort, EFFORT_INHERIT);
        assert!(review.effort.is_none());

        // Stored exact pref + explicit effort survives resolution.
        f.service
            .set(
                user,
                AuxModelTask::SessionTitle,
                selection("openai", "gpt-4.1", Some("high")),
            )
            .await
            .unwrap();
        let pinned = f
            .service
            .resolve_route(user, AuxModelTask::SessionTitle, Some(&primary))
            .await
            .unwrap();
        assert_eq!(pinned.model_id.as_deref(), Some("gpt-4.1"));
        assert_eq!(pinned.reasoning_effort, "high");
        assert_eq!(pinned.effort.as_deref(), Some("high"));
        assert!(!pinned.used_fallback);
    }

    #[tokio::test]
    async fn resolve_route_falls_back_when_catalog_or_model_is_missing() {
        let f = fixture();
        let user = Uuid::now_v7();

        // Empty catalog, no route, no primary: Ok with a symbolic route.
        let empty = f
            .service
            .resolve_route(user, AuxModelTask::SessionTitle, None)
            .await
            .unwrap();
        assert_eq!(empty.model, AuxModelSource::Auxiliary);
        assert!(empty.model_id.is_none());
        assert!(empty.effort.is_none());

        // Saved exact route, then the model leaves the catalog.
        f.models.insert(model("vanishing", None, None, None)).await;
        f.service
            .set(
                user,
                AuxModelTask::SessionTitle,
                selection("openai", "vanishing", None),
            )
            .await
            .unwrap();
        assert!(f.models.delete_model("vanishing").await.unwrap());
        let primary = model("conversation-model", Some(user), None, None);
        let fallback = f
            .service
            .resolve_route(user, AuxModelTask::SessionTitle, Some(&primary))
            .await
            .unwrap();
        assert_eq!(fallback.model_id.as_deref(), Some("conversation-model"));
        assert!(fallback.used_fallback);

        // Clearing the preference returns to the declared default without failing.
        f.service
            .set(
                user,
                AuxModelTask::SessionTitle,
                AuxModelSelection::default(),
            )
            .await
            .unwrap();
        let defaulted = f
            .service
            .resolve_route(user, AuxModelTask::SessionTitle, Some(&primary))
            .await
            .unwrap();
        assert_eq!(defaulted.model_id.as_deref(), Some("conversation-model"));
    }

    #[tokio::test]
    async fn resolve_route_skips_unavailable_shared_candidates() {
        let f = fixture();
        let user = Uuid::now_v7();
        f.models.insert(model("gpt-4.1", None, None, None)).await;
        f.configs.insert(
            SHARED_CONFIG_KEY,
            json!({
                "model": "automatic",
                "reasoningEffort": "medium",
                "candidates": [
                    {"provider": "deepseek-account", "model": "missing-model"},
                    {"provider": "openai", "model": "gpt-4.1"},
                ],
            }),
        );
        let report = f
            .service
            .resolve_route(user, AuxModelTask::TimelineReport, None)
            .await
            .unwrap();
        assert_eq!(report.model_id.as_deref(), Some("gpt-4.1"));
        assert_eq!(report.reasoning_effort, "medium");
        assert_eq!(report.effort.as_deref(), Some("medium"));
        assert!(!report.used_fallback);
    }

    #[tokio::test]
    async fn list_projects_stored_routes_without_catalog_validation() {
        let f = fixture();
        let user = Uuid::now_v7();
        f.models.insert(model("gone", None, None, None)).await;
        f.service
            .set(
                user,
                AuxModelTask::Compaction,
                selection("openai", "gone", Some("high")),
            )
            .await
            .unwrap();
        assert!(f.models.delete_model("gone").await.unwrap());

        let listed = f.service.list(user).await.unwrap();
        assert_eq!(listed.len(), 5);
        assert_eq!(
            listed[4],
            AuxModelRoute {
                task: AuxModelTask::Compaction,
                model: exact("openai", "gone"),
                reasoning_effort: "high".into(),
            }
        );
    }
}
