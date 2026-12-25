#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

/// One row of `access_grants` (migration 0001 columns).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessGrantRecord {
    pub id: Uuid,
    pub resource_type: String,
    pub resource_id: Uuid,
    pub principal_type: String,
    pub principal_id: String,
    pub permission: String,
    pub created_at: DateTime<Utc>,
}

/// Caller-supplied grant element (vendor `normalize_access_grants` input).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessGrantInput {
    pub principal_type: String,
    pub principal_id: String,
    pub permission: String,
}

/// Vendor `normalize_access_grants` rules: keep valid principals/permissions,
/// anyone only as public read, dedupe by (`principal_type`, `principal_id`,
/// `permission`) preserving first occurrence. `team` is deferred (teams are
/// not in the Dokk v1 schema).
#[must_use]
pub fn normalize_grants(grants: Vec<AccessGrantInput>) -> Vec<AccessGrantInput> {
    let mut out: Vec<AccessGrantInput> = Vec::new();
    for g in grants {
        let valid_principal = matches!(g.principal_type.as_str(), "user" | "group" | "anyone");
        let valid_permission = matches!(g.permission.as_str(), "read" | "write");
        if !valid_principal || !valid_permission || g.principal_id.is_empty() {
            continue;
        }
        if g.principal_type == "anyone" && (g.principal_id != "*" || g.permission != "read") {
            continue;
        }
        let duplicate = out.iter().any(|o| {
            o.principal_type == g.principal_type
                && o.principal_id == g.principal_id
                && o.permission == g.permission
        });
        if !duplicate {
            out.push(g);
        }
    }
    out
}

#[async_trait]
pub trait AccessGrantStore: Send + Sync {
    async fn list_grants(
        &self,
        resource_type: &str,
        resource_id: Uuid,
    ) -> Result<Vec<AccessGrantRecord>, crate::error::ServerError>;
    /// Full replace for one resource; inputs are normalized before insert.
    async fn replace_grants(
        &self,
        resource_type: &str,
        resource_id: Uuid,
        grants: Vec<AccessGrantInput>,
    ) -> Result<Vec<AccessGrantRecord>, crate::error::ServerError>;
    /// Remove every grant held by a principal (group delete cascade).
    async fn delete_grants_for_principal(
        &self,
        principal_type: &str,
        principal_id: &str,
    ) -> Result<u64, crate::error::ServerError>;
}
