use std::time::Duration;

use dokk_client::auth::SessionTokens;

pub(crate) const SESSION_BLOB_VERSION: u64 = 1;
pub(crate) const REFRESH_TICK: Duration = Duration::from_secs(30);

pub(crate) const LOGIN_NOT_STARTED: u8 = 0;
pub(crate) const LOGIN_PENDING: u8 = 1;
pub(crate) const LOGIN_APPROVED: u8 = 2;
pub(crate) const LOGIN_FAILED: u8 = 3;

/// Swift-Keychain persistence seam. Sync, off-main callbacks (R9).
#[uniffi::export(with_foreign)]
pub trait DokkSessionStore: Send + Sync {
    fn load(&self) -> Option<String>;
    fn save(&self, blob: String);
    fn clear(&self);
}

pub(crate) fn session_to_blob(tokens: &SessionTokens) -> String {
    serde_json::json!({ "version": SESSION_BLOB_VERSION, "tokens": tokens }).to_string()
}

pub(crate) fn session_from_blob(blob: &str) -> Option<SessionTokens> {
    let value: serde_json::Value = serde_json::from_str(blob).ok()?;
    if value.get("version")?.as_u64()? != SESSION_BLOB_VERSION {
        return None;
    }
    serde_json::from_value(value.get("tokens")?.clone()).ok()
}
