//! Unit and service tests for aux-model catalog validation, per-model effort
//! policy, and concrete route resolution (mock stores; no network).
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

    use super::super::catalog::{
        available_models, find_target, provider_of, supported_efforts, validate_effort,
    };
    use super::super::catalog_test_support::{exact, model, shared_automatic};
    use super::super::resolve::plan_resolution;
    use super::super::types::{
        AuxModelSharedConfig, AuxModelSharedRoute, AuxModelSource, AuxModelTarget, AuxModelTask,
        EFFORT_INHERIT, EFFORT_LOWEST,
    };

    #[test]
    fn provider_is_derived_from_base_model_id() {
        assert_eq!(provider_of(&model("a", None, None, None)), "openai");
        assert_eq!(
            provider_of(&model("a", None, Some("gpt-4.1"), None)),
            "openai"
        );
        assert_eq!(
            provider_of(&model("a", None, Some("ollama:qwen"), None)),
            "ollama"
        );
        assert_eq!(
            provider_of(&model("a", None, Some("demo:assistant"), None)),
            "demo"
        );
        assert_eq!(
            provider_of(&model("a", None, Some("acp:demo"), None)),
            "acp"
        );
    }

    #[test]
    fn catalog_is_global_plus_owned_models() {
        let owner = Uuid::now_v7();
        let other = Uuid::now_v7();
        let models = vec![
            model("global", None, None, None),
            model("owned", Some(owner), None, None),
            model("hidden", Some(other), None, None),
        ];
        let ids: Vec<_> = available_models(models, owner)
            .into_iter()
            .map(|model| model.id)
            .collect();
        assert_eq!(ids, ["global", "owned"]);
    }

    #[test]
    fn exact_target_matches_model_id_then_base_model_id_then_suffix() {
        let catalog = vec![
            model("alias", None, Some("gpt-4.1"), None),
            model("demo-assistant", None, Some("demo:assistant"), None),
        ];
        let by_id = AuxModelTarget {
            provider: "openai".into(),
            model: "alias".into(),
        };
        assert_eq!(find_target(&catalog, &by_id).unwrap().id, "alias");

        let by_base = AuxModelTarget {
            provider: "openai".into(),
            model: "gpt-4.1".into(),
        };
        assert_eq!(find_target(&catalog, &by_base).unwrap().id, "alias");

        let by_suffix = AuxModelTarget {
            provider: "demo".into(),
            model: "assistant".into(),
        };
        assert_eq!(
            find_target(&catalog, &by_suffix).unwrap().id,
            "demo-assistant"
        );

        let wrong_provider = AuxModelTarget {
            provider: "openai".into(),
            model: "assistant".into(),
        };
        assert!(find_target(&catalog, &wrong_provider).is_none());

        let unknown = AuxModelTarget {
            provider: "openai".into(),
            model: "no-such-model".into(),
        };
        assert!(find_target(&catalog, &unknown).is_none());
    }

    #[test]
    fn supported_efforts_use_model_meta_or_provider_defaults() {
        assert_eq!(
            supported_efforts(&model("a", None, None, None)),
            ["low", "medium", "high"]
        );
        assert_eq!(
            supported_efforts(&model("a", None, Some("ollama:qwen"), None)),
            ["low", "medium", "high"]
        );
        assert!(supported_efforts(&model("a", None, Some("demo:assistant"), None)).is_empty());
        assert!(supported_efforts(&model("a", None, Some("acp:demo"), None)).is_empty());

        let advertised = json!({"reasoning": {"efforts": ["minimal", "high"]}});
        assert_eq!(
            supported_efforts(&model("a", None, None, Some(advertised))),
            ["minimal", "high"]
        );
        let none = json!({"reasoning": {"efforts": []}});
        assert!(supported_efforts(&model("a", None, None, Some(none))).is_empty());
        let malformed = json!({"reasoning": {"efforts": "high"}});
        assert_eq!(
            supported_efforts(&model("a", None, None, Some(malformed))),
            ["low", "medium", "high"]
        );
    }

    #[test]
    fn validate_effort_accepts_policies_and_model_advertised_ids() {
        let openai = model("gpt", None, None, None);
        let demo = model("demo", None, Some("demo:assistant"), None);
        let advertised = model(
            "adv",
            None,
            None,
            Some(json!({"reasoning": {"efforts": ["low", "high"]}})),
        );
        for policy in [EFFORT_LOWEST, EFFORT_INHERIT] {
            assert!(validate_effort(policy, Some(&openai)).is_ok());
            assert!(validate_effort(policy, Some(&demo)).is_ok());
            assert!(validate_effort(policy, None).is_ok());
        }
        assert!(validate_effort("medium", Some(&openai)).is_ok());
        assert!(validate_effort("high", Some(&advertised)).is_ok());
        assert!(validate_effort("medium", None).is_ok());
        assert!(validate_effort("minimal", None).is_err());
        assert!(validate_effort("minimal", Some(&openai)).is_err());
        assert!(validate_effort("minimal", Some(&advertised)).is_err());
        assert!(validate_effort("low", Some(&demo)).is_err());

        let err = validate_effort("high", Some(&demo)).unwrap_err();
        assert!(matches!(&err, ServerError::InvalidRequest(_)));
        assert!(err.to_string().contains("UNSUPPORTED_REASONING_EFFORT"));
    }

    #[test]
    fn plan_resolution_uses_catalog_and_documented_fallback() {
        let catalog = vec![
            model("primary-candidate", None, None, None),
            model("gpt-4.1", None, None, None),
        ];
        let shared = shared_automatic(&[("deepseek-account", "missing"), ("openai", "gpt-4.1")]);

        // Per-task exact pref in the catalog: no fallback, explicit effort kept.
        let pref = exact("openai", "gpt-4.1");
        let resolved = plan_resolution(
            AuxModelTask::SessionTitle,
            Some(&pref),
            Some("high"),
            &shared,
            None,
            &catalog,
        );
        assert_eq!(resolved.model, pref);
        assert_eq!(resolved.model_id.as_deref(), Some("gpt-4.1"));
        assert_eq!(resolved.reasoning_effort, "high");
        assert_eq!(resolved.effort.as_deref(), Some("high"));
        assert!(!resolved.used_fallback);

        // Shared automatic skips a candidate missing from the catalog.
        let resolved = plan_resolution(
            AuxModelTask::TimelineReport,
            None,
            None,
            &shared,
            None,
            &catalog,
        );
        assert_eq!(resolved.model, exact("openai", "gpt-4.1"));
        assert_eq!(resolved.model_id.as_deref(), Some("gpt-4.1"));
        assert!(!resolved.used_fallback);

        // Saved exact route whose model left the catalog falls back to primary.
        let primary = model("conversation-model", Some(Uuid::now_v7()), None, None);
        let gone = exact("openai", "gone");
        let resolved = plan_resolution(
            AuxModelTask::SessionTitle,
            Some(&gone),
            None,
            &AuxModelSharedConfig::default(),
            Some(&primary),
            &catalog,
        );
        assert_eq!(resolved.model_id.as_deref(), Some("conversation-model"));
        assert_eq!(resolved.model, exact("openai", "conversation-model"));
        assert!(resolved.used_fallback);

        // No route and no primary: documented fallback is the first catalog model.
        let resolved = plan_resolution(
            AuxModelTask::AutoReview,
            None,
            None,
            &AuxModelSharedConfig::default(),
            None,
            &catalog,
        );
        assert_eq!(resolved.model_id.as_deref(), Some("primary-candidate"));
        assert!(resolved.used_fallback);
        assert_eq!(resolved.reasoning_effort, EFFORT_INHERIT);
    }

    #[test]
    fn plan_resolution_without_catalog_or_primary_stays_symbolic() {
        let shared = AuxModelSharedConfig::default();
        let title = plan_resolution(AuxModelTask::SessionTitle, None, None, &shared, None, &[]);
        assert_eq!(title.model, AuxModelSource::Auxiliary);
        assert!(title.model_id.is_none());
        assert!(title.effort.is_none());
        assert!(!title.used_fallback);

        let review = plan_resolution(AuxModelTask::AutoReview, None, None, &shared, None, &[]);
        assert_eq!(review.model, AuxModelSource::Primary);
        assert!(review.model_id.is_none());
        assert!(review.effort.is_none());
    }

    #[test]
    fn plan_resolution_resolves_concrete_effort_and_downgrades_unsupported() {
        let catalog = vec![
            model("gpt", None, None, None),
            model("demo", None, Some("demo:assistant"), None),
            model(
                "adv",
                None,
                None,
                Some(json!({"reasoning": {"efforts": ["low", "high"]}})),
            ),
        ];
        let shared = AuxModelSharedConfig {
            model: AuxModelSharedRoute::Automatic,
            reasoning_effort: Some("medium".into()),
            candidates: vec![AuxModelTarget {
                provider: "openai".into(),
                model: "gpt".into(),
            }],
        };

        // `lowest` picks the first advertised effort.
        let title = plan_resolution(
            AuxModelTask::SessionTitle,
            None,
            None,
            &shared,
            None,
            &catalog,
        );
        assert_eq!(title.reasoning_effort, EFFORT_LOWEST);
        assert_eq!(title.effort.as_deref(), Some("low"));

        // `inherit` adopts a shared effort the selected model supports.
        let report = plan_resolution(
            AuxModelTask::TimelineReport,
            None,
            None,
            &shared,
            None,
            &catalog,
        );
        assert_eq!(report.reasoning_effort, "medium");
        assert_eq!(report.effort.as_deref(), Some("medium"));

        // Explicit effort advertised by the model is kept.
        let adv = exact("openai", "adv");
        let explicit = plan_resolution(
            AuxModelTask::Translation,
            Some(&adv),
            Some("high"),
            &shared,
            None,
            &catalog,
        );
        assert_eq!(explicit.effort.as_deref(), Some("high"));

        // Explicit effort the resolved model does not support yields no effort.
        let demo = exact("demo", "demo");
        let unsupported = plan_resolution(
            AuxModelTask::Translation,
            Some(&demo),
            Some("high"),
            &shared,
            None,
            &catalog,
        );
        assert_eq!(unsupported.reasoning_effort, "high");
        assert!(unsupported.effort.is_none());

        // A model advertising no reasoning effort resolves to no concrete effort.
        let demo_title = plan_resolution(
            AuxModelTask::SessionTitle,
            Some(&demo),
            None,
            &shared,
            None,
            &catalog,
        );
        assert!(demo_title.effort.is_none());

        // `inherit` with a shared effort the model does not advertise yields none.
        let adv_report = plan_resolution(
            AuxModelTask::TimelineReport,
            Some(&adv),
            None,
            &shared,
            None,
            &catalog,
        );
        assert_eq!(adv_report.reasoning_effort, EFFORT_INHERIT);
        assert!(adv_report.effort.is_none());
    }
}
