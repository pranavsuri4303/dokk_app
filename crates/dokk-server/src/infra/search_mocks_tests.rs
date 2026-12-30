//! Tests for the in-memory session-search mock.
#![allow(missing_docs, clippy::assert_is_empty)]

use chrono::{DateTime, Duration, Utc};
use uuid::Uuid;

use super::search_mocks::{MockSearchMessage, MockSessionSearchStore};
use crate::store::SessionSearchStore;

fn message(
    session_id: Uuid,
    title: Option<&str>,
    role: &str,
    content: &str,
    created_at: DateTime<Utc>,
) -> MockSearchMessage {
    MockSearchMessage::new(session_id, title, role, content, created_at)
}

#[tokio::test]
async fn mock_search_matches_content_case_insensitively() {
    let session = Uuid::now_v7();
    let store = MockSessionSearchStore::with_messages(vec![message(
        session,
        Some("Deploy plan"),
        "user",
        "We should deploy the PIPELINE tonight",
        Utc::now(),
    )]);

    let hits = store.search(Uuid::nil(), "pipeline", 10).await.unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].session_id, session);
    assert_eq!(hits[0].title.as_deref(), Some("Deploy plan"));
    assert_eq!(hits[0].kind, "prompt");
    assert!(hits[0].score > 2.0);
    assert_eq!(hits[0].excerpt, "We should deploy the PIPELINE tonight");

    assert!(store
        .search(Uuid::nil(), "missing", 10)
        .await
        .unwrap()
        .is_empty());
    assert!(store
        .search(Uuid::nil(), "   ", 10)
        .await
        .unwrap()
        .is_empty());
    assert!(store
        .search(Uuid::nil(), "pipeline", 0)
        .await
        .unwrap()
        .is_empty());
    assert!(store
        .search(Uuid::nil(), "pipeline", -5)
        .await
        .unwrap()
        .is_empty());
}

#[tokio::test]
async fn mock_search_ranks_prompt_above_response_then_newer_first() {
    let base = Utc::now() - Duration::minutes(10);
    let oldest = Uuid::now_v7();
    let middle = Uuid::now_v7();
    let newest = Uuid::now_v7();
    let store = MockSessionSearchStore::with_messages(vec![
        message(oldest, Some("Old"), "user", "needle in old prompt", base),
        message(
            newest,
            Some("New"),
            "assistant",
            "needle in new response",
            Utc::now(),
        ),
        message(
            middle,
            Some("Mid"),
            "user",
            "needle in mid prompt",
            base + Duration::seconds(30),
        ),
    ]);

    let hits = store.search(Uuid::nil(), "needle", 10).await.unwrap();
    assert_eq!(
        hits.iter().map(|h| h.session_id).collect::<Vec<_>>(),
        vec![middle, oldest, newest]
    );
    assert_eq!(
        hits.iter().map(|h| h.kind.as_str()).collect::<Vec<_>>(),
        vec!["prompt", "prompt", "response"]
    );
    assert!(hits[0].score > hits[2].score);
    assert!(hits[1].score > hits[2].score);
    assert_eq!(
        hits[0].score.total_cmp(&hits[1].score),
        std::cmp::Ordering::Equal
    );
}

#[tokio::test]
async fn mock_search_keeps_one_hit_per_session_and_respects_limit() {
    let base = Utc::now() - Duration::minutes(5);
    let first = Uuid::now_v7();
    let second = Uuid::now_v7();
    let third = Uuid::now_v7();
    let store = MockSessionSearchStore::with_messages(vec![
        message(first, None, "user", "needle prompt", base),
        message(
            first,
            None,
            "assistant",
            "needle response",
            base + Duration::seconds(10),
        ),
        message(
            second,
            None,
            "user",
            "needle second",
            base + Duration::seconds(20),
        ),
        message(
            third,
            None,
            "user",
            "needle third",
            base + Duration::seconds(30),
        ),
    ]);

    let all = store.search(Uuid::nil(), "needle", 10).await.unwrap();
    assert_eq!(all.len(), 3);
    let first_hit = all
        .iter()
        .find(|h| h.session_id == first)
        .expect("first session hit");
    assert_eq!(first_hit.kind, "prompt");
    assert_eq!(first_hit.title, None);

    let limited = store.search(Uuid::nil(), "needle", 2).await.unwrap();
    assert_eq!(
        limited.iter().map(|h| h.session_id).collect::<Vec<_>>(),
        vec![third, second]
    );
}

#[tokio::test]
async fn mock_search_excerpt_is_bounded_and_centered_on_match() {
    let session = Uuid::now_v7();
    let middle = format!("{}needle {}", "a ".repeat(120), "b ".repeat(120));
    let tail = format!("needle {}", "c ".repeat(200));
    let store = MockSessionSearchStore::with_messages(vec![
        message(session, None, "user", &middle, Utc::now()),
        message(Uuid::now_v7(), None, "user", &tail, Utc::now()),
    ]);

    let hits = store.search(Uuid::nil(), "needle", 10).await.unwrap();
    assert_eq!(hits.len(), 2);
    for hit in &hits {
        assert!(hit.excerpt.chars().count() <= 160, "{}", hit.excerpt);
        assert!(hit.excerpt.contains("needle"), "{}", hit.excerpt);
    }
    let centered = hits
        .iter()
        .find(|h| h.session_id == session)
        .expect("middle hit");
    assert!(centered.excerpt.starts_with('…'));
    assert!(centered.excerpt.ends_with('…'));
}

#[tokio::test]
async fn mock_search_maps_roles_to_field_kinds() {
    let tool_session = Uuid::now_v7();
    let system_session = Uuid::now_v7();
    let store = MockSessionSearchStore::with_messages(vec![
        message(tool_session, None, "tool", "needle tool output", Utc::now()),
        message(
            system_session,
            None,
            "system",
            "needle system context",
            Utc::now(),
        ),
    ]);

    let hits = store.search(Uuid::nil(), "needle", 10).await.unwrap();
    assert_eq!(hits.len(), 2);
    let tool_hit = hits
        .iter()
        .find(|h| h.session_id == tool_session)
        .expect("tool hit");
    let system_hit = hits
        .iter()
        .find(|h| h.session_id == system_session)
        .expect("system hit");
    assert_eq!(tool_hit.kind, "tool-result");
    assert_eq!(system_hit.kind, "response");
    assert!(tool_hit.score < system_hit.score);
}

#[tokio::test]
async fn mock_search_is_scoped_to_the_authenticated_user() {
    let owner = Uuid::now_v7();
    let other = Uuid::now_v7();
    let visible = Uuid::now_v7();
    let hidden = Uuid::now_v7();
    let store = MockSessionSearchStore::with_messages(vec![
        message(visible, None, "user", "shared needle", Utc::now()).for_user(owner),
        message(hidden, None, "user", "shared needle", Utc::now()).for_user(other),
    ]);

    let hits = store.search(owner, "needle", 10).await.unwrap();
    assert_eq!(
        hits.iter().map(|hit| hit.session_id).collect::<Vec<_>>(),
        vec![visible]
    );
}
