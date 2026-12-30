//! MCP domain logic: CRUD + ownership over the managed fleet. The live
//! stdio/streamable-HTTP client, status union, reconnect, and
//! `mcp__<server>__<tool>` registration are owned by [`super::runtime`].
#![allow(missing_docs, clippy::missing_errors_doc, clippy::too_many_arguments)]

use std::sync::Arc;

use chrono::Utc;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{McpServerPatch, McpServerRecord, McpServerStore};

use super::client::McpError;
use super::runtime::McpRuntime;
use super::tools::public_tool_name;
use super::types::{
    view, CreateMcpServerRequest, McpServerStatusView, McpServerView, McpToolView,
    UpdateMcpServerRequest,
};

/// Managed MCP fleet domain service.
pub struct McpServerService {
    store: Arc<dyn McpServerStore>,
    runtime: Arc<McpRuntime>,
}

impl McpServerService {
    #[must_use]
    pub fn new(store: Arc<dyn McpServerStore>, runtime: Arc<McpRuntime>) -> Self {
        Self { store, runtime }
    }

    fn with_status(&self, record: &McpServerRecord) -> McpServerView {
        view(record, self.runtime.snapshot_status(record.id))
    }

    pub async fn list(&self, user_id: Uuid) -> Result<Vec<McpServerView>, ServerError> {
        let records = self.store.list(user_id).await?;
        Ok(records.iter().map(|r| self.with_status(r)).collect())
    }

    pub async fn get(&self, id: Uuid, user_id: Uuid) -> Result<McpServerView, ServerError> {
        let record = self
            .store
            .get(id, user_id)
            .await?
            .ok_or_else(|| ServerError::NotFound("mcp server not found".into()))?;
        Ok(self.with_status(&record))
    }

    pub async fn create(
        &self,
        user_id: Uuid,
        req: CreateMcpServerRequest,
    ) -> Result<McpServerView, ServerError> {
        let now = Utc::now();
        let record = McpServerRecord {
            id: Uuid::now_v7(),
            user_id,
            name: req.name,
            transport: req.transport,
            command: req.command,
            args: req.args,
            env: req.env,
            cwd: req.cwd,
            url: req.url,
            enabled: req.enabled,
            config: req.config,
            created_at: now,
            updated_at: now,
        };
        validate_record(&record)?;
        ensure_unique_name(self.store.as_ref(), user_id, &record.name, None).await?;
        let record = self.store.create(record).await?;
        if record.enabled {
            self.runtime.ensure_mounted(&record, false);
        }
        Ok(self.with_status(&record))
    }

    pub async fn update(
        &self,
        id: Uuid,
        user_id: Uuid,
        req: UpdateMcpServerRequest,
    ) -> Result<McpServerView, ServerError> {
        let existing = self
            .store
            .get(id, user_id)
            .await?
            .ok_or_else(|| ServerError::NotFound("mcp server not found".into()))?;
        let patch = McpServerPatch {
            name: req.name,
            transport: req.transport,
            command: req.command,
            args: req.args,
            env: req.env,
            cwd: req.cwd,
            url: req.url,
            enabled: req.enabled,
            config: req.config,
        };
        let merged = apply_patch(&existing, &patch);
        validate_record(&merged)?;
        if patch.name.is_some() && merged.name != existing.name {
            ensure_unique_name(self.store.as_ref(), user_id, &merged.name, Some(id)).await?;
        }
        let record = self.store.update(id, user_id, patch).await?;
        self.runtime.ensure_mounted(&record, false);
        Ok(self.with_status(&record))
    }

    pub async fn delete(&self, id: Uuid, user_id: Uuid) -> Result<bool, ServerError> {
        if !self.store.delete(id, user_id).await? {
            return Err(ServerError::NotFound("mcp server not found".into()));
        }
        self.runtime.remove(id);
        Ok(true)
    }

    pub async fn connect(&self, id: Uuid, user_id: Uuid) -> Result<McpServerView, ServerError> {
        let record = self
            .store
            .update(
                id,
                user_id,
                McpServerPatch {
                    enabled: Some(true),
                    ..Default::default()
                },
            )
            .await?;
        self.runtime.ensure_mounted(&record, false);
        Ok(self.with_status(&record))
    }

    pub async fn disconnect(&self, id: Uuid, user_id: Uuid) -> Result<McpServerView, ServerError> {
        let record = self
            .store
            .update(
                id,
                user_id,
                McpServerPatch {
                    enabled: Some(false),
                    ..Default::default()
                },
            )
            .await?;
        self.runtime.remove(id);
        Ok(self.with_status(&record))
    }

    pub async fn restart(&self, id: Uuid, user_id: Uuid) -> Result<McpServerView, ServerError> {
        let record = self
            .store
            .get(id, user_id)
            .await?
            .ok_or_else(|| ServerError::NotFound("mcp server not found".into()))?;
        self.runtime.ensure_mounted(&record, true);
        Ok(self.with_status(&record))
    }

    pub async fn status(
        &self,
        id: Uuid,
        user_id: Uuid,
    ) -> Result<McpServerStatusView, ServerError> {
        let record = self
            .store
            .get(id, user_id)
            .await?
            .ok_or_else(|| ServerError::NotFound("mcp server not found".into()))?;
        Ok(self.runtime.status(record.id, record.enabled))
    }

    pub async fn tools(&self, id: Uuid, user_id: Uuid) -> Result<Vec<McpToolView>, ServerError> {
        let record = self
            .store
            .get(id, user_id)
            .await?
            .ok_or_else(|| ServerError::NotFound("mcp server not found".into()))?;
        let tools = self.runtime.tools(record.id).map_err(map_mcp_err)?;
        Ok(tools
            .into_iter()
            .map(|t| McpToolView {
                name: t.name.clone(),
                public_name: public_tool_name(&record.name, &t.name),
                description: t.description,
                input_schema: t.input_schema,
                output_schema: t.output_schema,
            })
            .collect())
    }
}

fn map_mcp_err(e: McpError) -> ServerError {
    match e {
        McpError::NotConnected => ServerError::Conflict("mcp server has no live connection".into()),
        other => ServerError::Downstream(other.to_string()),
    }
}

fn validate_record(record: &McpServerRecord) -> Result<(), ServerError> {
    if record.name.trim().is_empty() {
        return Err(ServerError::InvalidRequest("name must not be blank".into()));
    }
    validate_transport(
        &record.transport,
        record.command.as_deref(),
        record.url.as_deref(),
        record.args.is_some(),
        record.env.is_some(),
        record.cwd.as_deref(),
    )
}

fn validate_transport(
    transport: &str,
    command: Option<&str>,
    url: Option<&str>,
    has_args: bool,
    has_env: bool,
    cwd: Option<&str>,
) -> Result<(), ServerError> {
    match transport {
        "stdio" => {
            if command.is_none_or(str::is_empty) {
                return Err(ServerError::InvalidRequest(
                    "stdio requires a non-empty command".into(),
                ));
            }
            if url.is_some() {
                return Err(ServerError::InvalidRequest("stdio must not set url".into()));
            }
        }
        "streamable-http" => {
            if url.is_none_or(str::is_empty) {
                return Err(ServerError::InvalidRequest(
                    "streamable-http requires a non-empty url".into(),
                ));
            }
            if command.is_some() || has_args || has_env || cwd.is_some() {
                return Err(ServerError::InvalidRequest(
                    "streamable-http must not set command, args, env, or cwd".into(),
                ));
            }
        }
        other => {
            return Err(ServerError::InvalidRequest(format!(
                "unknown transport: {other}"
            )));
        }
    }
    Ok(())
}

fn apply_patch(record: &McpServerRecord, patch: &McpServerPatch) -> McpServerRecord {
    let mut merged = record.clone();
    if let Some(name) = &patch.name {
        merged.name.clone_from(name);
    }
    if let Some(transport) = &patch.transport {
        merged.transport.clone_from(transport);
    }
    if patch.command.is_some() {
        merged.command.clone_from(&patch.command);
    }
    if patch.args.is_some() {
        merged.args.clone_from(&patch.args);
    }
    if patch.env.is_some() {
        merged.env.clone_from(&patch.env);
    }
    if patch.cwd.is_some() {
        merged.cwd.clone_from(&patch.cwd);
    }
    if patch.url.is_some() {
        merged.url.clone_from(&patch.url);
    }
    if let Some(enabled) = patch.enabled {
        merged.enabled = enabled;
    }
    if patch.config.is_some() {
        merged.config.clone_from(&patch.config);
    }
    merged
}

async fn ensure_unique_name(
    store: &dyn McpServerStore,
    user_id: Uuid,
    name: &str,
    exclude: Option<Uuid>,
) -> Result<(), ServerError> {
    let existing = store.list(user_id).await?;
    if existing
        .iter()
        .any(|s| s.name == name && Some(s.id) != exclude)
    {
        return Err(ServerError::Conflict(
            "mcp server name already exists".into(),
        ));
    }
    Ok(())
}
