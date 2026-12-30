//! Repository ports for the server application layer. Postgres adapters
#![allow(missing_docs)]
//! live in [`crate::infra`]; mock stores for unit tests live there too.

pub mod access_grants;
pub mod api_keys;
pub mod approvals;
pub mod aux_models;
pub mod chats;
pub mod compaction;
pub mod configs;
pub mod connections;
pub mod credentials;
pub mod files;
pub mod folders;
pub mod groups;
pub mod knowledge;
pub mod knowledge_chunks;
pub mod mcp;
pub mod models;
pub mod pins;
pub mod prompts;
pub mod realtime;
pub mod search;
pub mod session_events;
pub mod sessions;
pub mod tools;
pub mod users;
pub mod workspaces;

pub use access_grants::{normalize_grants, AccessGrantInput, AccessGrantRecord, AccessGrantStore};
pub use api_keys::{ApiKeyRecord, ApiKeyStore};
pub use approvals::{ApprovalRecord, ApprovalStore};
pub use aux_models::{AuxModelPrefRecord, AuxModelStore};
pub use chats::{ChatListParams, ChatRecord, ChatStore, History, MessageRecord, MessageStore};
pub use compaction::{CompactionRecord, CompactionStore};
pub use configs::{ConfigRecord, ConfigStore};
pub use connections::{ConnectionRecord, ConnectionStore};
pub use credentials::{CredentialRecord, CredentialStore};
pub use files::{ContentStatus, FileRecord, FileStore};
pub use folders::{FolderRecord, FolderStore};
pub use groups::{GroupRecord, GroupStore, GroupSummary, GroupUpdate};
pub use knowledge::{
    DirectoryDeleteOutcome, KnowledgeDirectoryRecord, KnowledgeFileLink, KnowledgeFilter,
    KnowledgeListItem, KnowledgeListQuery, KnowledgePermission, KnowledgeRecord, KnowledgeScope,
    KnowledgeStore,
};
pub use knowledge_chunks::{
    ChunkHit, ChunkSearch, KnowledgeChunkRecord, KnowledgeChunkStore, NewChunk, EMBEDDING_DIM,
};
pub use mcp::{McpServerPatch, McpServerRecord, McpServerStore};
pub use models::{ModelRecord, ModelStore};
pub use pins::{PinRecord, PinStore};
pub use prompts::{PromptHistoryRecord, PromptRecord, PromptStore};
pub use realtime::{RealtimeHandle, SequenceAllocator};
pub use search::{MessageToEmbed, NewMessageEmbedding, SearchHit, SessionSearchStore};
pub use session_events::{EventLogStore, SessionEventRecord};
pub use sessions::{SessionRecord, SessionStore};
pub use tools::{ToolServerPatch, ToolServerRecord, ToolServerStore};
pub use users::{UserRecord, UserStore};
pub use workspaces::{WorkspaceRecord, WorkspaceResourceRecord, WorkspaceStore};
