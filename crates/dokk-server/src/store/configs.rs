#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde_json::Value;

/// Vendor key of the persisted signup gate (routers/auths.py:130,965).
pub const SIGNUP_ENABLED_KEY: &str = "ui.enable_signup";

/// One row of the global `config` key-value table (migration 0001).
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigRecord {
    pub key: String,
    pub value: Value,
    pub updated_at: Option<DateTime<Utc>>,
}

#[async_trait]
pub trait ConfigStore: Send + Sync {
    async fn get(&self, key: &str) -> Result<Option<ConfigRecord>, crate::error::ServerError>;

    async fn get_many(&self, keys: &[&str])
        -> Result<Vec<ConfigRecord>, crate::error::ServerError>;

    async fn get_all(&self) -> Result<Vec<ConfigRecord>, crate::error::ServerError>;

    async fn get_namespace(
        &self,
        namespace: &str,
    ) -> Result<Vec<ConfigRecord>, crate::error::ServerError>;

    async fn upsert(&self, entries: Vec<(String, Value)>) -> Result<(), crate::error::ServerError>;

    /// Persisted signup gate; `None` when no row exists (callers fall back).
    async fn get_signup_enabled(&self) -> Result<Option<bool>, crate::error::ServerError>;

    /// Persist the signup gate (`ui.enable_signup`).
    async fn set_signup_enabled(&self, enabled: bool) -> Result<(), crate::error::ServerError>;
}
