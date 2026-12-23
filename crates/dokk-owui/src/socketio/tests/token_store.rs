//! Token store tests.

use super::*;

#[test]
fn token_store_shares_latest_token_and_redacts_debug() {
    let store = TokenStore::new();
    let clone = store.clone();
    assert_eq!(store.get(), None);
    store.set("synthetic-token-a");
    assert_eq!(clone.get().as_deref(), Some("synthetic-token-a"));
    clone.set("synthetic-token-b");
    assert_eq!(store.get().as_deref(), Some("synthetic-token-b"));
    // Rotation composition: auth_with reads the latest store value.
    assert_eq!(
        connect_auth_payload(&store.get().unwrap()),
        json!({ "token": "synthetic-token-b" })
    );
    store.clear();
    assert_eq!(clone.get(), None);
    let debug = format!("{store:?}");
    assert!(!debug.contains("synthetic"), "{debug}");
}
