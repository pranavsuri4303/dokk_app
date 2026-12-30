//! Model-facing capability registry. A capability is the inspectable contract
//! (name, source, JSON schema, approval policy) that sits in front of a `Tool`.
//! Execution stays on the `Tool`; this registry drives the approval boundary
//! that `loop.rs` consults before calling any tool.

#![allow(missing_docs)]

use std::collections::HashMap;

use serde_json::Value;

use crate::acp::PermissionMode;

/// Where a capability comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapabilitySource {
    /// Dokk-native tool (default for the `Tool` trait).
    Native,
    /// MCP tool registered as `mcp__<server>__<tool>`.
    Mcp,
    /// Reserved for the workspace-files lane.
    WorkspaceFiles,
    /// Reserved for the git/forge lane.
    Git,
}

/// Approval policy applied at the execution boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalPolicy {
    /// Execute without asking.
    Auto,
    /// Create a durable approval and pause the turn (`AwaitingApproval`).
    Ask,
    /// Never execute; the turn receives a blocked tool result.
    Deny,
}

impl ApprovalPolicy {
    /// Effective policy for a capability under a per-turn permission mode.
    ///
    /// `Deny` always wins. MCP capabilities start from `Ask` and escalate to
    /// `Auto` only under auto-approve modes; every other source keeps its
    /// declared policy.
    #[must_use]
    pub fn resolve(source: CapabilitySource, declared: Self, mode: PermissionMode) -> Self {
        if declared == Self::Deny {
            return Self::Deny;
        }
        match source {
            CapabilitySource::Mcp => {
                if matches!(mode, PermissionMode::Auto | PermissionMode::FullAccess) {
                    Self::Auto
                } else {
                    Self::Ask
                }
            }
            _ => declared,
        }
    }
}

/// Inspectable capability metadata (no execution).
#[derive(Debug, Clone)]
pub struct Capability {
    pub name: String,
    pub description: String,
    pub source: CapabilitySource,
    /// JSON Schema for the tool's `parameters` object.
    pub parameters: Value,
    pub policy: ApprovalPolicy,
}

/// Name-keyed registry of capabilities, inspectable without executing anything.
#[derive(Default)]
pub struct CapabilityRegistry {
    by_name: HashMap<String, Capability>,
}

impl CapabilityRegistry {
    pub fn register(&mut self, capability: Capability) {
        self.by_name.insert(capability.name.clone(), capability);
    }

    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Capability> {
        self.by_name.get(name)
    }

    /// All registered capabilities, sorted by name.
    #[must_use]
    pub fn list(&self) -> Vec<&Capability> {
        let mut caps: Vec<&Capability> = self.by_name.values().collect();
        caps.sort_by(|a, b| a.name.cmp(&b.name));
        caps
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_name.is_empty()
    }

    /// Effective execution policy for a named capability under `mode`;
    /// `None` when the capability is unknown.
    #[must_use]
    pub fn policy_for(&self, name: &str, mode: PermissionMode) -> Option<ApprovalPolicy> {
        let capability = self.by_name.get(name)?;
        Some(ApprovalPolicy::resolve(
            capability.source,
            capability.policy,
            mode,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn cap(source: CapabilitySource, policy: ApprovalPolicy) -> Capability {
        Capability {
            name: "t".into(),
            description: "d".into(),
            source,
            parameters: json!({"type": "object"}),
            policy,
        }
    }

    #[test]
    fn mcp_asks_under_default_and_auto_under_auto_approve_modes() {
        assert_eq!(
            ApprovalPolicy::resolve(
                CapabilitySource::Mcp,
                ApprovalPolicy::Ask,
                PermissionMode::Supervised
            ),
            ApprovalPolicy::Ask
        );
        assert_eq!(
            ApprovalPolicy::resolve(
                CapabilitySource::Mcp,
                ApprovalPolicy::Ask,
                PermissionMode::AutoAcceptEdits
            ),
            ApprovalPolicy::Ask
        );
        assert_eq!(
            ApprovalPolicy::resolve(
                CapabilitySource::Mcp,
                ApprovalPolicy::Ask,
                PermissionMode::Auto
            ),
            ApprovalPolicy::Auto
        );
        assert_eq!(
            ApprovalPolicy::resolve(
                CapabilitySource::Mcp,
                ApprovalPolicy::Ask,
                PermissionMode::FullAccess
            ),
            ApprovalPolicy::Auto
        );
    }

    #[test]
    fn deny_always_wins_and_native_keeps_declared_policy() {
        assert_eq!(
            ApprovalPolicy::resolve(
                CapabilitySource::Native,
                ApprovalPolicy::Deny,
                PermissionMode::FullAccess
            ),
            ApprovalPolicy::Deny
        );
        assert_eq!(
            ApprovalPolicy::resolve(
                CapabilitySource::Native,
                ApprovalPolicy::Ask,
                PermissionMode::FullAccess
            ),
            ApprovalPolicy::Ask
        );
    }

    #[test]
    fn registry_inspects_without_executing() {
        let mut registry = CapabilityRegistry::default();
        registry.register(cap(CapabilitySource::Native, ApprovalPolicy::Auto));
        let mut mcp = cap(CapabilitySource::Mcp, ApprovalPolicy::Ask);
        mcp.name = "mcp_t".into();
        registry.register(mcp);

        assert_eq!(registry.list().len(), 2);
        assert!(registry.get("t").is_some());
        assert!(registry.get("mcp_t").is_some());
        assert_eq!(
            registry.policy_for("t", PermissionMode::FullAccess),
            Some(ApprovalPolicy::Auto)
        );
        assert_eq!(
            registry.policy_for("mcp_t", PermissionMode::Supervised),
            Some(ApprovalPolicy::Ask)
        );
        assert_eq!(
            registry.policy_for("mcp_t", PermissionMode::Auto),
            Some(ApprovalPolicy::Auto)
        );
    }
}
