#![allow(clippy::too_many_lines, clippy::assert_is_empty)]
use chrono::{DateTime, Duration, Utc};
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use crate::infra::search_pg::PgSessionSearchStore;
use crate::knowledge::embedder::embed_text;
use crate::require_db;
use crate::store::{NewMessageEmbedding, SessionSearchStore};

async fn connect(url: &str) -> PgPool {
    crate::infra::migrated_test_pool(url).await
}

async fn insert_chat(
    pool: &PgPool,
    chat_id: Uuid,
    user_id: Uuid,
    title: Option<&str>,
    updated_at: DateTime<Utc>,
) {
    sqlx::query(
        "INSERT INTO chats (id, user_id, title, created_at, updated_at) VALUES ($1, $2, $3, now(), $4)",
    )
    .bind(chat_id)
    .bind(user_id)
    .bind(title)
    .bind(updated_at)
    .execute(pool)
    .await
    .expect("insert test chat");
}

async fn insert_message(
    pool: &PgPool,
    chat_id: Uuid,
    user_id: Uuid,
    role: &str,
    content: Option<Value>,
    created_at: DateTime<Utc>,
) {
    sqlx::query(
        "INSERT INTO messages (id, chat_id, user_id, role, content, created_at, updated_at) VALUES ($1, $2, $3, $4, $5, $6, $6)",
    )
    .bind(Uuid::now_v7())
    .bind(chat_id)
    .bind(user_id)
    .bind(role)
    .bind(content)
    .bind(created_at)
    .execute(pool)
    .await
    .expect("insert test message");
}

async fn insert_message_id(
    pool: &PgPool,
    chat_id: Uuid,
    user_id: Uuid,
    role: &str,
    content: Option<Value>,
    created_at: DateTime<Utc>,
) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO messages (id, chat_id, user_id, role, content, created_at, updated_at) VALUES ($1, $2, $3, $4, $5, $6, $6)",
    )
    .bind(id)
    .bind(chat_id)
    .bind(user_id)
    .bind(role)
    .bind(content)
    .bind(created_at)
    .execute(pool)
    .await
    .expect("insert test message");
    id
}

#[tokio::test]
async fn pg_search_matches_message_content_and_maps_role_kind() {
    let pool = connect(&require_db!()).await;
    let uid = Uuid::now_v7();
    crate::infra::insert_test_user(&pool, uid).await;
    let token = Uuid::now_v7().to_string();
    let chat_id = Uuid::now_v7();
    insert_chat(&pool, chat_id, uid, Some("PG Search Title"), Utc::now()).await;
    insert_message(
        &pool,
        chat_id,
        uid,
        "user",
        Some(json!(format!("Deploy the {token} pipeline"))),
        Utc::now(),
    )
    .await;

    let store = PgSessionSearchStore::new(pool);
    let hits = store.search(uid, &token.to_uppercase(), 10).await.unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].session_id, chat_id);
    assert_eq!(hits[0].title.as_deref(), Some("PG Search Title"));
    assert_eq!(hits[0].kind, "prompt");
    assert!(hits[0].score > 2.0);
    assert_eq!(hits[0].excerpt, format!("Deploy the {token} pipeline"));

    assert!(store
        .search(uid, &format!("missing-{token}"), 10)
        .await
        .unwrap()
        .is_empty());
    assert!(store.search(uid, "   ", 10).await.unwrap().is_empty());
    assert!(store.search(uid, &token, 0).await.unwrap().is_empty());
}

#[tokio::test]
async fn pg_search_never_returns_another_users_session() {
    let pool = connect(&require_db!()).await;
    let owner = Uuid::now_v7();
    let other = Uuid::now_v7();
    crate::infra::insert_test_user(&pool, owner).await;
    crate::infra::insert_test_user(&pool, other).await;
    let token = Uuid::now_v7().to_string();
    let owner_chat = Uuid::now_v7();
    let other_chat = Uuid::now_v7();
    insert_chat(&pool, owner_chat, owner, None, Utc::now()).await;
    insert_chat(&pool, other_chat, other, None, Utc::now()).await;
    insert_message(
        &pool,
        owner_chat,
        owner,
        "user",
        Some(json!(format!("owner {token}"))),
        Utc::now(),
    )
    .await;
    insert_message(
        &pool,
        other_chat,
        other,
        "user",
        Some(json!(format!("other {token}"))),
        Utc::now(),
    )
    .await;

    let store = PgSessionSearchStore::new(pool);
    let hits = store.search(owner, &token, 10).await.unwrap();
    assert_eq!(
        hits.iter().map(|hit| hit.session_id).collect::<Vec<_>>(),
        vec![owner_chat]
    );
}

#[tokio::test]
async fn pg_search_returns_one_hit_per_session_ordered_by_recency() {
    let pool = connect(&require_db!()).await;
    let uid = Uuid::now_v7();
    crate::infra::insert_test_user(&pool, uid).await;
    let token = Uuid::now_v7().to_string();
    let base = Utc::now() - Duration::minutes(5);

    let older_chat = Uuid::now_v7();
    insert_chat(&pool, older_chat, uid, Some("Older"), base).await;
    insert_message(
        &pool,
        older_chat,
        uid,
        "user",
        Some(json!(format!("{token} old prompt"))),
        base - Duration::seconds(20),
    )
    .await;
    insert_message(
        &pool,
        older_chat,
        uid,
        "assistant",
        Some(json!(format!("{token} newer response"))),
        base - Duration::seconds(10),
    )
    .await;

    let newer_chat = Uuid::now_v7();
    insert_chat(
        &pool,
        newer_chat,
        uid,
        Some("Newer"),
        base + Duration::seconds(60),
    )
    .await;
    insert_message(
        &pool,
        newer_chat,
        uid,
        "user",
        Some(json!(format!("{token} newest prompt"))),
        base + Duration::seconds(30),
    )
    .await;

    let store = PgSessionSearchStore::new(pool);
    let hits = store.search(uid, &token, 10).await.unwrap();
    assert_eq!(
        hits.iter().map(|h| h.session_id).collect::<Vec<_>>(),
        vec![newer_chat, older_chat]
    );
    // One hit per session: the newest matching message represents the older chat.
    assert_eq!(hits[0].kind, "prompt");
    assert_eq!(hits[1].kind, "response");
    assert!(hits[1].excerpt.contains("newer response"));
    assert!(!hits[1].excerpt.contains("old prompt"));

    let limited = store.search(uid, &token, 1).await.unwrap();
    assert_eq!(limited.len(), 1);
    assert_eq!(limited[0].session_id, newer_chat);
}

#[tokio::test]
async fn pg_search_escapes_like_wildcards() {
    let pool = connect(&require_db!()).await;
    let uid = Uuid::now_v7();
    crate::infra::insert_test_user(&pool, uid).await;
    let token = Uuid::now_v7().to_string();

    let plain_chat = Uuid::now_v7();
    insert_chat(&pool, plain_chat, uid, None, Utc::now()).await;
    insert_message(
        &pool,
        plain_chat,
        uid,
        "user",
        Some(json!(format!("progress {token} done"))),
        Utc::now(),
    )
    .await;
    let percent_chat = Uuid::now_v7();
    insert_chat(&pool, percent_chat, uid, None, Utc::now()).await;
    insert_message(
        &pool,
        percent_chat,
        uid,
        "user",
        Some(json!(format!("progress {token}% done"))),
        Utc::now(),
    )
    .await;

    let store = PgSessionSearchStore::new(pool);
    let hits = store.search(uid, &format!("{token}%"), 10).await.unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].session_id, percent_chat);
}

#[tokio::test]
async fn pg_search_extracts_block_content_and_ignores_null() {
    let pool = connect(&require_db!()).await;
    let uid = Uuid::now_v7();
    crate::infra::insert_test_user(&pool, uid).await;
    let token = Uuid::now_v7().to_string();

    let block_chat = Uuid::now_v7();
    insert_chat(&pool, block_chat, uid, None, Utc::now()).await;
    insert_message(
        &pool,
        block_chat,
        uid,
        "assistant",
        Some(json!([{"type": "text", "text": format!("block {token} text")}])),
        Utc::now(),
    )
    .await;
    let null_chat = Uuid::now_v7();
    insert_chat(&pool, null_chat, uid, None, Utc::now()).await;
    insert_message(&pool, null_chat, uid, "user", None, Utc::now()).await;

    let store = PgSessionSearchStore::new(pool);
    let hits = store.search(uid, &token, 10).await.unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].session_id, block_chat);
    assert_eq!(hits[0].kind, "response");
    assert_eq!(hits[0].excerpt, format!("block {token} text"));
}

#[tokio::test]
async fn pg_search_ignores_title_only_hits_and_bounds_excerpt() {
    let pool = connect(&require_db!()).await;
    let uid = Uuid::now_v7();
    crate::infra::insert_test_user(&pool, uid).await;
    let token = Uuid::now_v7().to_string();

    let title_only = Uuid::now_v7();
    insert_chat(
        &pool,
        title_only,
        uid,
        Some(&format!("title {token}")),
        Utc::now(),
    )
    .await;
    insert_message(
        &pool,
        title_only,
        uid,
        "user",
        Some(json!("unrelated body")),
        Utc::now(),
    )
    .await;

    let long_chat = Uuid::now_v7();
    insert_chat(&pool, long_chat, uid, None, Utc::now()).await;
    let long = format!("{}needle {token} {}", "a ".repeat(120), "b ".repeat(120));
    insert_message(&pool, long_chat, uid, "user", Some(json!(long)), Utc::now()).await;

    let store = PgSessionSearchStore::new(pool);
    let hits = store.search(uid, &token, 10).await.unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].session_id, long_chat);
    assert!(
        hits[0].excerpt.chars().count() <= 160,
        "{}",
        hits[0].excerpt
    );
    assert!(hits[0].excerpt.contains(&token), "{}", hits[0].excerpt);
}

#[tokio::test]
async fn pg_search_semantic_retrieves_nearest_embedding() {
    let pool = connect(&require_db!()).await;
    let uid = Uuid::now_v7();
    crate::infra::insert_test_user(&pool, uid).await;

    let pipeline_chat = Uuid::now_v7();
    insert_chat(&pool, pipeline_chat, uid, Some("Pipeline"), Utc::now()).await;
    let pipeline_msg = insert_message_id(
        &pool,
        pipeline_chat,
        uid,
        "user",
        Some(json!("configure the deployment pipeline")),
        Utc::now(),
    )
    .await;
    let food_chat = Uuid::now_v7();
    insert_chat(&pool, food_chat, uid, Some("Food"), Utc::now()).await;
    let food_msg = insert_message_id(
        &pool,
        food_chat,
        uid,
        "user",
        Some(json!("a recipe for chocolate cake")),
        Utc::now(),
    )
    .await;

    let store = PgSessionSearchStore::new(pool);
    let embedded = store
        .index_embeddings(vec![
            NewMessageEmbedding {
                message_id: pipeline_msg,
                chat_id: pipeline_chat,
                user_id: uid,
                kind: "prompt".into(),
                content: "configure the deployment pipeline".into(),
                model: "all-minilm".into(),
                embedding: embed_text("configure the deployment pipeline"),
            },
            NewMessageEmbedding {
                message_id: food_msg,
                chat_id: food_chat,
                user_id: uid,
                kind: "prompt".into(),
                content: "a recipe for chocolate cake".into(),
                model: "all-minilm".into(),
                embedding: embed_text("a recipe for chocolate cake"),
            },
        ])
        .await
        .unwrap();
    assert_eq!(embedded, 2);

    let hits = store
        .search_semantic(uid, &embed_text("deploy the pipeline"), 10)
        .await
        .unwrap();
    assert!(!hits.is_empty());
    assert_eq!(hits[0].session_id, pipeline_chat);
    assert_eq!(hits[0].kind, "semantic");
    assert!((0.0..=1.0).contains(&hits[0].score));
    assert_eq!(hits[0].title.as_deref(), Some("Pipeline"));
    assert!(hits[0].excerpt.contains("deployment"));
}

#[tokio::test]
async fn pg_search_backfill_tracks_coverage_and_skips_indexed() {
    let pool = connect(&require_db!()).await;
    let uid = Uuid::now_v7();
    crate::infra::insert_test_user(&pool, uid).await;
    let chat = Uuid::now_v7();
    insert_chat(&pool, chat, uid, None, Utc::now()).await;
    let base = Utc::now() - Duration::minutes(1);
    insert_message_id(&pool, chat, uid, "user", Some(json!("hello world")), base).await;
    insert_message_id(
        &pool,
        chat,
        uid,
        "assistant",
        Some(json!("hi there")),
        base + Duration::seconds(1),
    )
    .await;

    let store = PgSessionSearchStore::new(pool);
    let (indexed, total) = store.embedding_coverage(uid).await.unwrap();
    assert_eq!((indexed, total), (0, 2));

    let pending = store.unembedded_messages(uid, 10).await.unwrap();
    assert_eq!(pending.len(), 2);
    assert_eq!(pending[0].kind, "response");
    assert_eq!(pending[1].kind, "prompt");

    let rows = pending
        .into_iter()
        .map(|m| NewMessageEmbedding {
            message_id: m.message_id,
            chat_id: m.chat_id,
            user_id: m.user_id,
            kind: m.kind,
            content: m.content.clone(),
            model: "all-minilm".into(),
            embedding: embed_text(&m.content),
        })
        .collect();
    let n = store.index_embeddings(rows).await.unwrap();
    assert_eq!(n, 2);

    let (indexed, total) = store.embedding_coverage(uid).await.unwrap();
    assert_eq!((indexed, total), (2, 2));
    assert!(store.unembedded_messages(uid, 10).await.unwrap().is_empty());
}
