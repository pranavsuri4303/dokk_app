#[cfg(test)]
use super::*;
use crate::auth::AuthSource;
use crate::error::DokkClientError;
use crate::mock::MockTransport;
use crate::transport::HttpMethod;
use serde_json::json;

// ------------------------------------------------------------------
// list() tests (existing contract)
// ------------------------------------------------------------------

#[tokio::test]
async fn models_list_decodes_vendor_data_wrapper_and_model_fields() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        MODELS_PATH,
        200,
        json!({
            "data": [
                {
                    "id": "qwen4-max",
                    "name": "Qwen4 Max",
                    "object": "model",
                    "created": 1_700_000_000_i64,
                    "owned_by": "openai",
                    "info": {
                        "id": "qwen4-max",
                        "base_model_id": "gpt-4",
                        "name": "Qwen4 Max",
                        "meta": { "description": null },
                        "params": { "temperature": 0.7 }
                    }
                },
                {
                    "id": "qwen3.8-flash",
                    "name": "qwen3.8-flash",
                    "object": "model",
                    "created": 0,
                    "owned_by": "ollama"
                }
            ]
        }),
    );
    let models = ModelsResource::new(mock.clone(), AuthSource::ApiKey("sk-x".into()))
        .list()
        .await
        .unwrap();
    assert_eq!(models.len(), 2);
    assert_eq!(models[0].id, "qwen4-max");
    assert_eq!(models[0].owned_by.as_deref(), Some("openai"));
    assert_eq!(models[0].object.as_deref(), Some("model"));
    assert_eq!(models[0].created, Some(1_700_000_000));
    assert_eq!(models[0].base_model_id(), Some("gpt-4"));
    assert_eq!(models[1].display(), "qwen3.8-flash");
    assert_eq!(models[1].owned_by.as_deref(), Some("ollama"));
    assert_eq!(models[1].base_model_id(), None);
    assert_eq!(mock.call_count(), 1);
}

#[tokio::test]
async fn models_list_requires_vendor_data_wrapper() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        MODELS_PATH,
        200,
        json!([{ "id": "qwen4-max", "name": "Qwen4 Max" }]),
    );
    let err = ModelsResource::new(mock, AuthSource::ApiKey("sk-x".into()))
        .list()
        .await
        .unwrap_err();
    assert!(matches!(err, DokkClientError::Decode(_)), "{err:?}");
}

#[tokio::test]
async fn http_error_propagates_from_resource() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        MODELS_PATH,
        401,
        json!({ "detail": "Not authenticated" }),
    );
    let err = ModelsResource::new(mock.clone(), AuthSource::ApiKey("sk-bad".into()))
        .list()
        .await
        .unwrap_err();
    assert!(matches!(err, DokkClientError::Http { status: 401, .. }));
    assert_eq!(mock.call_count(), 1);
}

// ------------------------------------------------------------------
// get_by_id() tests — wire-shape (R4)
// ------------------------------------------------------------------

#[tokio::test]
async fn model_detail_wire_shape_uses_query_param_not_path_segment() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/models/model?id=qwen4-max",
        200,
        json!({
            "version_id": "v1",
            "id": "qwen4-max",
            "user_id": "user-abc",
            "base_model_id": "gpt-4",
            "name": "Qwen4 Max",
            "params": { "temperature": 0.7 },
            "meta": { "profile_image_url": "/static/img.png", "description": "Qwen4 Max model" },
            "access_grants": [],
            "is_active": true,
            "updated_at": 1_700_000_000_i64,
            "created_at": 1_700_000_000_i64,
            "user": null,
            "write_access": false
        }),
    );
    let detail = ModelsResource::new(mock.clone(), AuthSource::ApiKey("sk-x".into()))
        .get_by_id("qwen4-max")
        .await
        .unwrap();
    assert_eq!(detail.version_id.as_deref(), Some("v1"));
    assert_eq!(detail.id, "qwen4-max");
    assert_eq!(detail.user_id, "user-abc");
    assert_eq!(detail.base_model_id.as_deref(), Some("gpt-4"));
    assert_eq!(detail.name, "Qwen4 Max");
    assert_eq!(detail.params["temperature"], 0.7);
    assert_eq!(detail.meta["description"], "Qwen4 Max model");
    assert_eq!(detail.access_grants, []);
    assert!(detail.is_active);
    assert_eq!(detail.updated_at, 1_700_000_000);
    assert_eq!(detail.created_at, 1_700_000_000);
    assert_eq!(detail.user, None);
    assert_eq!(detail.write_access, Some(false));

    let calls = mock.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, "/api/v1/models/model");
    assert_eq!(
        calls[0].query,
        vec![("id".to_string(), "qwen4-max".to_string())]
    );
}

#[tokio::test]
async fn model_detail_with_user_and_write_access() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/models/model?id=qwen3.8-flash",
        200,
        json!({
            "id": "qwen3.8-flash",
            "user_id": "user-xyz",
            "name": "qwen3.8-flash",
            "params": {},
            "meta": {},
            "access_grants": [
                {
                    "id": "grant-1",
                    "resource_type": "model",
                    "resource_id": "qwen3.8-flash",
                    "principal_type": "user",
                    "principal_id": "user-xyz",
                    "permission": "write",
                    "created_at": 1_700_000_001_i64
                }
            ],
            "is_active": true,
            "updated_at": 1_700_000_001_i64,
            "created_at": 1_700_000_000_i64,
            "user": {
                "id": "user-xyz",
                "name": "Test User",
                "role": "admin",
                "email": "test@example.com"
            },
            "write_access": true
        }),
    );
    let detail = ModelsResource::new(mock.clone(), AuthSource::ApiKey("sk-x".into()))
        .get_by_id("qwen3.8-flash")
        .await
        .unwrap();
    assert_eq!(detail.id, "qwen3.8-flash");
    assert!(detail.version_id.is_none());
    assert_eq!(detail.user_id, "user-xyz");
    assert!(detail.base_model_id.is_none());
    assert_eq!(detail.access_grants.len(), 1);
    let grant = &detail.access_grants[0];
    assert_eq!(grant.id, "grant-1");
    assert_eq!(grant.resource_type, "model");
    assert_eq!(grant.principal_type, "user");
    assert_eq!(grant.permission, "write");
    assert_eq!(grant.created_at, 1_700_000_001);
    let user = detail.user.as_ref().unwrap();
    assert_eq!(user.id, "user-xyz");
    assert_eq!(user.name, "Test User");
    assert_eq!(user.role, "admin");
    assert_eq!(user.email.as_deref(), Some("test@example.com"));
    assert_eq!(detail.write_access, Some(true));
}

#[tokio::test]
async fn model_detail_not_found_maps_to_404() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/models/model?id=unknown",
        404,
        json!({ "detail": "Not Found" }),
    );
    let err = ModelsResource::new(mock.clone(), AuthSource::ApiKey("sk-x".into()))
        .get_by_id("unknown")
        .await
        .unwrap_err();
    assert!(
        matches!(err, DokkClientError::Http { status: 404, .. }),
        "{err:?}"
    );
    assert_eq!(mock.call_count(), 1);
}

#[tokio::test]
async fn model_detail_access_denied_maps_to_401() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/models/model?id=secret-model",
        401,
        json!({ "detail": "Access Prohibited" }),
    );
    let err = ModelsResource::new(mock.clone(), AuthSource::ApiKey("sk-x".into()))
        .get_by_id("secret-model")
        .await
        .unwrap_err();
    assert!(
        matches!(err, DokkClientError::Http { status: 401, .. }),
        "{err:?}"
    );
}

#[tokio::test]
async fn model_detail_id_with_slash_is_query_encoded() {
    let mock = std::sync::Arc::new(MockTransport::new());
    let id_with_slash = "ext:conn/store";
    mock.canned(
        HttpMethod::Get,
        "/api/v1/models/model?id=ext%3Aconn%2Fstore",
        200,
        json!({
            "id": "ext:conn/store",
            "user_id": "user-1",
            "name": "External Model",
            "params": {},
            "meta": {},
            "is_active": true,
            "updated_at": 0_i64,
            "created_at": 0_i64
        }),
    );
    let detail = ModelsResource::new(mock.clone(), AuthSource::ApiKey("sk-x".into()))
        .get_by_id(id_with_slash)
        .await
        .unwrap();
    assert_eq!(detail.id, id_with_slash);
    let calls = mock.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].path, "/api/v1/models/model");
    assert_eq!(
        calls[0].query,
        vec![("id".to_string(), id_with_slash.to_string())]
    );
}

#[tokio::test]
async fn model_detail_timestamps_are_unix_seconds() {
    let mock = std::sync::Arc::new(MockTransport::new());
    let ts: i64 = 1_779_580_800;
    mock.canned(
        HttpMethod::Get,
        "/api/v1/models/model?id=ts-test",
        200,
        json!({
            "id": "ts-test",
            "user_id": "user-1",
            "name": "Timestamp Test",
            "params": {},
            "meta": {},
            "is_active": true,
            "updated_at": ts,
            "created_at": ts
        }),
    );
    let detail = ModelsResource::new(mock.clone(), AuthSource::ApiKey("sk-x".into()))
        .get_by_id("ts-test")
        .await
        .unwrap();
    assert_eq!(detail.created_at, 1_779_580_800);
    assert_eq!(detail.updated_at, 1_779_580_800);
    assert!(detail.created_at > 1_000_000_000);
    assert!(detail.created_at < 3_000_000_000);
}
