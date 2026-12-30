//! Domain accessor factory methods for [`super::DokkClient`].
//!
//! Each method returns a resource handle that delegates to the shared
//! transport and credential of the parent client.

use super::DokkClient;
use crate::resources;

impl DokkClient {
    /// Models domain accessor (`client.models().list()`).
    #[must_use]
    pub fn models(&self) -> resources::ModelsResource {
        resources::ModelsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// Chats domain accessor (`client.chats().list()` / `.get(id)`).
    #[must_use]
    pub fn chats(&self) -> resources::ChatsResource {
        resources::ChatsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// Knowledge domain accessor (`client.knowledge().list()`).
    #[must_use]
    pub fn knowledge(&self) -> resources::KnowledgeResource {
        resources::KnowledgeResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `folders` domain accessor (R6 stub until Lane 1.2).
    #[must_use]
    pub fn folders(&self) -> resources::FoldersResource {
        resources::FoldersResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `pins` domain accessor (R6 stub until Lane 1.2).
    #[must_use]
    pub fn pins(&self) -> resources::PinsResource {
        resources::PinsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `prompts` domain accessor (R6 stub until Wave 2a-1).
    #[must_use]
    pub fn prompts(&self) -> resources::PromptsResource {
        resources::PromptsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `memories` domain accessor (R6 stub until Wave 2a-1).
    #[must_use]
    pub fn memories(&self) -> resources::MemoriesResource {
        resources::MemoriesResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `notes` domain accessor (R6 stub until Wave 2a-1).
    #[must_use]
    pub fn notes(&self) -> resources::NotesResource {
        resources::NotesResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `files` domain accessor (R6 stub until Wave 2a-1).
    #[must_use]
    pub fn files(&self) -> resources::FilesResource {
        resources::FilesResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `workspace-files` domain accessor (read-only workspace browser).
    #[must_use]
    pub fn workspace_files(&self) -> resources::WorkspaceFilesResource {
        resources::WorkspaceFilesResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `search` domain accessor (R6 stub until Wave 2a-1).
    #[must_use]
    pub fn search(&self) -> resources::SearchResource {
        resources::SearchResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `tasks` domain accessor (R6 stub until Wave 2a-2).
    #[must_use]
    pub fn tasks(&self) -> resources::TasksResource {
        resources::TasksResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `utils` domain accessor (R6 stub until Wave 2a-2).
    #[must_use]
    pub fn utils(&self) -> resources::UtilsResource {
        resources::UtilsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `channels` domain accessor (R6 stub until Wave 2b-1).
    #[must_use]
    pub fn channels(&self) -> resources::ChannelsResource {
        resources::ChannelsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `comments` domain accessor (R6 stub until Wave 2b-1).
    #[must_use]
    pub fn comments(&self) -> resources::CommentsResource {
        resources::CommentsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `notifications` domain accessor (R6 stub until Wave 2b-1).
    #[must_use]
    pub fn notifications(&self) -> resources::NotificationsResource {
        resources::NotificationsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `users` domain accessor (R6 stub until Wave 2b-1).
    #[must_use]
    pub fn users(&self) -> resources::UsersResource {
        resources::UsersResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `groups` domain accessor (R6 stub until Wave 2b-1).
    #[must_use]
    pub fn groups(&self) -> resources::GroupsResource {
        resources::GroupsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `teams` domain accessor (R6 stub until Wave 2b-1).
    #[must_use]
    pub fn teams(&self) -> resources::TeamsResource {
        resources::TeamsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `images` domain accessor (R6 stub until Wave 2b-2).
    #[must_use]
    pub fn images(&self) -> resources::ImagesResource {
        resources::ImagesResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `audio` domain accessor (R6 stub until Wave 2b-2).
    #[must_use]
    pub fn audio(&self) -> resources::AudioResource {
        resources::AudioResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `videos` domain accessor (R6 stub until Wave 2b-2).
    #[must_use]
    pub fn videos(&self) -> resources::VideosResource {
        resources::VideosResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `artifacts` domain accessor (R6 stub until Wave 2b-2).
    #[must_use]
    pub fn artifacts(&self) -> resources::ArtifactsResource {
        resources::ArtifactsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `canvases` domain accessor (R6 stub until Wave 2b-2).
    #[must_use]
    pub fn canvases(&self) -> resources::CanvasesResource {
        resources::CanvasesResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `tools` domain accessor (R6 stub until Wave 2c-1).
    #[must_use]
    pub fn tools(&self) -> resources::ToolsResource {
        resources::ToolsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `mcp` domain accessor (R6 stub until Wave 2c-1).
    #[must_use]
    pub fn mcp(&self) -> resources::McpResource {
        resources::McpResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `skills` domain accessor (R6 stub until Wave 2c-1).
    #[must_use]
    pub fn skills(&self) -> resources::SkillsResource {
        resources::SkillsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `functions` domain accessor (R6 stub until Wave 2c-1).
    #[must_use]
    pub fn functions(&self) -> resources::FunctionsResource {
        resources::FunctionsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `evaluations` domain accessor (R6 stub until Wave 2c-1).
    #[must_use]
    pub fn evaluations(&self) -> resources::EvaluationsResource {
        resources::EvaluationsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `apps` domain accessor (R6 stub until Wave 2c-1).
    #[must_use]
    pub fn apps(&self) -> resources::AppsResource {
        resources::AppsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `automations` domain accessor (R6 stub until Wave 2c-2).
    #[must_use]
    pub fn automations(&self) -> resources::AutomationsResource {
        resources::AutomationsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `calendars` domain accessor (R6 stub until Wave 2c-2).
    #[must_use]
    pub fn calendars(&self) -> resources::CalendarsResource {
        resources::CalendarsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `pipelines` domain accessor (R6 stub until Wave 2c-2).
    #[must_use]
    pub fn pipelines(&self) -> resources::PipelinesResource {
        resources::PipelinesResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `system_model` domain accessor (R6 stub until Wave 2c-2).
    #[must_use]
    pub fn system_model(&self) -> resources::SystemModelResource {
        resources::SystemModelResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `templates` domain accessor (R6 stub until Wave 2c-2).
    #[must_use]
    pub fn templates(&self) -> resources::TemplatesResource {
        resources::TemplatesResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `sessions` domain accessor (read-only durable session event log).
    #[must_use]
    pub fn sessions(&self) -> resources::SessionsResource {
        resources::SessionsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `configs` domain accessor (R6 stub until Wave 2c-3).
    #[must_use]
    pub fn configs(&self) -> resources::ConfigsResource {
        resources::ConfigsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `connections` domain accessor.
    #[must_use]
    pub fn connections(&self) -> resources::ConnectionsResource {
        resources::ConnectionsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `activity` domain accessor (R6 stub until Wave 2c-3).
    #[must_use]
    pub fn activity(&self) -> resources::ActivityResource {
        resources::ActivityResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `mfa` domain accessor (R6 stub until Wave 2c-3).
    #[must_use]
    pub fn mfa(&self) -> resources::MfaResource {
        resources::MfaResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `machines` domain accessor (R6 stub until Wave 2c-3).
    #[must_use]
    pub fn machines(&self) -> resources::MachinesResource {
        resources::MachinesResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `runtimes` domain accessor (R6 stub until Wave 2c-3).
    #[must_use]
    pub fn runtimes(&self) -> resources::RuntimesResource {
        resources::RuntimesResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `tether` domain accessor (R6 stub until Wave 2c-3).
    #[must_use]
    pub fn tether(&self) -> resources::TetherResource {
        resources::TetherResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `health` domain accessor (R6 stub until Wave 2c-3). Named
    /// `health_domain` because [`DokkClient::health`] is the existing
    /// unauthenticated operational probe used by `dokk status`.
    #[must_use]
    pub fn health_domain(&self) -> resources::HealthResource {
        resources::HealthResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `analytics` domain accessor (R6 stub until Wave 2c-3).
    #[must_use]
    pub fn analytics(&self) -> resources::AnalyticsResource {
        resources::AnalyticsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `scim` domain accessor (R6 stub until Wave 2c-3).
    #[must_use]
    pub fn scim(&self) -> resources::ScimResource {
        resources::ScimResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `saml` domain accessor (R6 stub until Wave 2c-3).
    #[must_use]
    pub fn saml(&self) -> resources::SamlResource {
        resources::SamlResource::new(self.transport.clone(), self.auth.clone())
    }
}
