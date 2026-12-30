//! Aux-models wire DTOs (contract slice `docs/api/domains/aux-models.json`):
//! declared tasks, model sources, route/selection bodies, and the shared
//! auxiliary default read from the global `config` KV row.
#![allow(missing_docs)]

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Global `config` KV key holding the shared auxiliary-model default
/// (DSH `AuxiliaryModel.Config`: `model`, `reasoningEffort`, `candidates`).
pub const SHARED_CONFIG_KEY: &str = "auxiliary.default";

/// Declared effort policy: use the least effort the selected model supports.
pub const EFFORT_LOWEST: &str = "lowest";
/// Declared effort policy: permit the shared auxiliary effort.
pub const EFFORT_INHERIT: &str = "inherit";

/// One declared auxiliary task (contract `AuxModelTask`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AuxModelTask {
    SessionTitle,
    TimelineReport,
    Translation,
    AutoReview,
    Compaction,
}

impl AuxModelTask {
    /// Every declared task in contract declaration order.
    pub const ALL: [Self; 5] = [
        Self::SessionTitle,
        Self::TimelineReport,
        Self::Translation,
        Self::AutoReview,
        Self::Compaction,
    ];

    /// Stable wire id (`AuxModelTask` value and `aux_model_prefs.task`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SessionTitle => "session-title",
            Self::TimelineReport => "timeline-report",
            Self::Translation => "translation",
            Self::AutoReview => "auto-review",
            Self::Compaction => "compaction",
        }
    }

    /// Declared model source when the user has no override (DSH `bindSlot` defaults).
    #[must_use]
    pub fn default_model(self) -> AuxModelSource {
        match self {
            Self::SessionTitle | Self::TimelineReport | Self::Translation => {
                AuxModelSource::Auxiliary
            }
            Self::AutoReview | Self::Compaction => AuxModelSource::Primary,
        }
    }

    /// Declared effort policy when the user has no override (DSH `bindSlot` defaults).
    #[must_use]
    pub const fn default_effort(self) -> &'static str {
        match self {
            Self::SessionTitle | Self::Translation => EFFORT_LOWEST,
            Self::TimelineReport | Self::AutoReview | Self::Compaction => EFFORT_INHERIT,
        }
    }
}

impl fmt::Display for AuxModelTask {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for AuxModelTask {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|task| task.as_str() == value)
            .ok_or_else(|| format!("unknown auxiliary task `{value}`"))
    }
}

/// Exact provider/model pair (`{provider, model}` in contract routes).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuxModelTarget {
    pub provider: String,
    pub model: String,
}

/// A task's model source: `primary`, `auxiliary`, or an exact route.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuxModelSource {
    Primary,
    Auxiliary,
    Exact(AuxModelTarget),
}

impl Serialize for AuxModelSource {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            Self::Primary => serializer.serialize_str("primary"),
            Self::Auxiliary => serializer.serialize_str("auxiliary"),
            Self::Exact(target) => target.serialize(serializer),
        }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RawSource {
    Named(String),
    Exact(AuxModelTarget),
}

impl<'de> Deserialize<'de> for AuxModelSource {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        match RawSource::deserialize(deserializer)? {
            RawSource::Named(name) => match name.as_str() {
                "primary" => Ok(Self::Primary),
                "auxiliary" => Ok(Self::Auxiliary),
                other => Err(<D::Error as serde::de::Error>::custom(format!(
                    "unknown aux-model source `{other}`"
                ))),
            },
            RawSource::Exact(target) => Ok(Self::Exact(target)),
        }
    }
}

/// Effective route for one task (contract `AuxModelRoute` response item).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuxModelRoute {
    pub task: AuxModelTask,
    pub model: AuxModelSource,
    /// Resolved effort id or policy (`lowest` / `inherit`). `inherit` adopts
    /// the shared auxiliary effort only while the selected source is `auxiliary`.
    pub reasoning_effort: String,
}

/// Per-task override body (contract `AuxModelSelection`); omitted fields
/// follow the task's declared policy. [`super::service::AuxModelService::resolve`]
/// returns this type with both fields populated.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuxModelSelection {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<AuxModelSource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<String>,
}

impl AuxModelSelection {
    /// Project onto the wire route for `task`, filling omitted fields from
    /// the task's declared policy.
    #[must_use]
    pub fn route(&self, task: AuxModelTask) -> AuxModelRoute {
        AuxModelRoute {
            task,
            model: self.model.clone().unwrap_or_else(|| task.default_model()),
            reasoning_effort: self
                .reasoning_effort
                .clone()
                .unwrap_or_else(|| task.default_effort().to_string()),
        }
    }
}

/// Shared auxiliary model selector: `automatic` or an exact route.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum AuxModelSharedRoute {
    #[default]
    Automatic,
    Exact(AuxModelTarget),
}

impl Serialize for AuxModelSharedRoute {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            Self::Automatic => serializer.serialize_str("automatic"),
            Self::Exact(target) => target.serialize(serializer),
        }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RawSharedRoute {
    Named(String),
    Exact(AuxModelTarget),
}

impl<'de> Deserialize<'de> for AuxModelSharedRoute {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        match RawSharedRoute::deserialize(deserializer)? {
            RawSharedRoute::Named(name) if name == "automatic" => Ok(Self::Automatic),
            RawSharedRoute::Named(other) => Err(<D::Error as serde::de::Error>::custom(format!(
                "unknown shared aux-model route `{other}`"
            ))),
            RawSharedRoute::Exact(target) => Ok(Self::Exact(target)),
        }
    }
}

/// Shared auxiliary default stored at [`SHARED_CONFIG_KEY`]. Absent config
/// means `automatic` with no candidates, which falls back to the primary model.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuxModelSharedConfig {
    #[serde(default)]
    pub model: AuxModelSharedRoute,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<String>,
    #[serde(default)]
    pub candidates: Vec<AuxModelTarget>,
}
