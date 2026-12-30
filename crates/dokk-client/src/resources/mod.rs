//! Per-domain resource clients for the Dokk wire REST surface.
//!
//! Rule 4: `/openapi.json` is disabled on rocket-server, so the versioned
//! contract and the vendored server source are the truth. Fields modeled here
//! are the vendor-verified wire fields; anything else is ignored by serde.
//!
//! Each domain lives in its own file (invariant R1) and is reached through an
//! [`crate::DokkClient`] accessor (`client.chats()`, `client.models()`, ...).
//! Domains whose lanes have not landed yet are R6 stubs returning
//! [`DokkClientError::NotImplemented`] with the owning lane named in the hint.

mod activity;
mod analytics;
mod apps;
mod artifacts;
mod audio;
mod automations;
mod calendars;
mod canvases;
mod channels;
mod chats;
mod comments;
mod configs;
mod connections;
mod evaluations;
mod files;
mod folders;
mod functions;
mod groups;
mod health;
mod images;
mod knowledge;
mod machines;
mod mcp;
mod memories;
mod mfa;
mod models;
mod notes;
mod notifications;
mod pins;
mod pipelines;
mod prompts;
mod runtimes;
mod saml;
mod scim;
mod search;
mod sessions;
mod skills;
mod system_model;
mod tasks;
mod teams;
mod templates;
mod tether;
mod tools;
mod users;
mod utils;
mod videos;
#[path = "workspace-files.rs"]
mod workspace_files;

pub use activity::ActivityResource;
pub use analytics::AnalyticsResource;
pub use apps::AppsResource;
pub use artifacts::ArtifactsResource;
pub use audio::AudioResource;
pub use automations::AutomationsResource;
pub use calendars::CalendarsResource;
pub use canvases::CanvasesResource;
pub use channels::ChannelsResource;
pub use chats::{ChatListEntry, ChatsResource, CHATS_PATH};
pub use comments::CommentsResource;
pub use configs::{
    ConfigAppResponse, ConfigBanner, ConfigCodeInterpreterForm, ConfigConnectionsForm,
    ConfigFeatures, ConfigImportForm, ConfigModelsDefaults, ConfigModelsForm, ConfigOAuthPublic,
    ConfigPromptSuggestion, ConfigSetBannersForm, ConfigSetSuggestionsForm, ConfigSubagentsForm,
    ConfigSuggestionsResponse, ConfigValueMap, ConfigVisibilityForm, ConfigsResource,
};
pub use connections::{
    ConnectionResponse, ConnectionsResource, CreateConnectionRequest, UpdateConnectionRequest,
};
pub use evaluations::EvaluationsResource;
pub use files::{
    FileContentResponse, FileData, FileDetailResponse, FileListResponse, FileMessageResponse,
    FileModel, FileProcessStatus, FileUploadResponse, FilesResource,
};
pub use folders::FoldersResource;
pub use functions::FunctionsResource;
pub use groups::{
    GroupCreateForm, GroupExportResponse, GroupInfoResponse, GroupResponse, GroupUpdateForm,
    GroupsResource,
};
pub use health::HealthResource;
pub use images::ImagesResource;
pub use knowledge::{KnowledgeEntry, KnowledgeResource, KNOWLEDGE_PATH};
pub use machines::MachinesResource;
pub use mcp::McpResource;
pub use memories::MemoriesResource;
pub use mfa::MfaResource;
pub use models::{
    DokkClientAccessGrant, DokkClientModel, DokkClientModelDetail, DokkClientModelUser, ModelInfo,
    ModelsResource, MODELS_PATH, MODEL_DETAIL_PATH,
};
pub use notes::NotesResource;
pub use notifications::NotificationsResource;
pub use pins::PinsResource;
pub use pipelines::PipelinesResource;
pub use prompts::{
    PromptAccessResponse, PromptForm, PromptHistoryModel, PromptHistoryResponse, PromptMetaForm,
    PromptModel, PromptVersionForm, PromptsResource,
};
pub use runtimes::RuntimesResource;
pub use saml::SamlResource;
pub use scim::ScimResource;
pub use search::SearchResource;
pub use sessions::SessionsResource;
pub use skills::SkillsResource;
pub use system_model::SystemModelResource;
pub use tasks::TasksResource;
pub use teams::TeamsResource;
pub use templates::TemplatesResource;
pub use tether::TetherResource;
pub use tools::{ToolCreateForm, ToolServer, ToolUpdateForm, ToolsResource};
pub use users::{
    UserAdminConfig, UserListEntry, UserListQuery, UserListResponse, UserRow, UserUpdateForm,
    UsersResource,
};
pub use utils::UtilsResource;
pub use videos::VideosResource;
pub use workspace_files::{
    WorkspaceFileEntry, WorkspaceFileSearchMatch, WorkspaceFileStat, WorkspaceFileText,
    WorkspaceFilesListing, WorkspaceFilesResource, WorkspaceFilesSearchRequest,
    WorkspaceFilesSearchResult,
};

use serde::de::DeserializeOwned;

use crate::error::DokkClientError;
use crate::transport::{Transport, TransportRequest};

/// Send an auth-routed request and deserialize the JSON response.
///
/// The shared request path for resource domains: the credential rides on the
/// [`TransportRequest`] (rule 2 — the transport decides how it is presented),
/// non-2xx statuses surface as [`DokkClientError::Http`] with a scrubbed snippet,
/// and the body is decoded into `T`.
///
/// # Errors
///
/// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`].
pub async fn send_json<T: DeserializeOwned>(
    transport: &dyn Transport,
    req: TransportRequest,
) -> Result<T, DokkClientError> {
    let resp = transport.request(req).await?;
    resp.json()
}

#[cfg(test)]
mod stub_tests {
    use super::*;
    use crate::auth::AuthSource;
    use crate::mock::MockTransport;
    use std::sync::Arc;

    macro_rules! assert_stub {
        ($ty:ty, $hint:expr) => {{
            let resource = <$ty>::new(Arc::new(MockTransport::new()), AuthSource::Anonymous);
            let err = resource.list().await.unwrap_err();
            assert!(
                matches!(err, DokkClientError::NotImplemented(ref m) if m.contains($hint)),
                "{:?} must name its owning lane ({}): {err:?}",
                stringify!($ty),
                $hint
            );
        }};
    }

    #[tokio::test]
    async fn every_stub_reports_not_implemented_with_owning_lane() {
        assert_stub!(MemoriesResource, "Wave 2a-1");
        assert_stub!(NotesResource, "Wave 2a-1");
        assert_stub!(SearchResource, "Wave 2a-1");
        assert_stub!(TasksResource, "Wave 2a-2");
        assert_stub!(UtilsResource, "Wave 2a-2");
        assert_stub!(ChannelsResource, "Wave 2b-1");
        assert_stub!(CommentsResource, "Wave 2b-1");
        assert_stub!(NotificationsResource, "Wave 2b-1");
        assert_stub!(TeamsResource, "Wave 2b-1");
        assert_stub!(ImagesResource, "Wave 2b-2");
        assert_stub!(AudioResource, "Wave 2b-2");
        assert_stub!(VideosResource, "Wave 2b-2");
        assert_stub!(ArtifactsResource, "Wave 2b-2");
        assert_stub!(CanvasesResource, "Wave 2b-2");
        assert_stub!(McpResource, "Wave 2c-1");
        assert_stub!(SkillsResource, "Wave 2c-1");
        assert_stub!(FunctionsResource, "Wave 2c-1");
        assert_stub!(EvaluationsResource, "Wave 2c-1");
        assert_stub!(AppsResource, "Wave 2c-1");
        assert_stub!(AutomationsResource, "Wave 2c-2");
        assert_stub!(CalendarsResource, "Wave 2c-2");
        assert_stub!(PipelinesResource, "Wave 2c-2");
        assert_stub!(SystemModelResource, "Wave 2c-2");
        assert_stub!(TemplatesResource, "Wave 2c-2");
        assert_stub!(SessionsResource, "Wave 2c-2");
        assert_stub!(ActivityResource, "Wave 2c-3");
        assert_stub!(MfaResource, "Wave 2c-3");
        assert_stub!(MachinesResource, "Wave 2c-3");
        assert_stub!(RuntimesResource, "Wave 2c-3");
        assert_stub!(TetherResource, "Wave 2c-3");
        assert_stub!(HealthResource, "Wave 2c-3");
        assert_stub!(AnalyticsResource, "Wave 2c-3");
        assert_stub!(ScimResource, "Wave 2c-3");
        assert_stub!(SamlResource, "Wave 2c-3");
    }
}
