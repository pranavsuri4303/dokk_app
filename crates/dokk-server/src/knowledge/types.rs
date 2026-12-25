#![allow(missing_docs)]
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::files::types::FileResponse;
use crate::store::access_grants::AccessGrantRecord;
use crate::store::knowledge::{KnowledgeDirectoryRecord, KnowledgeRecord};
use crate::store::{FileRecord, UserRecord};

#[derive(Debug, Serialize, Clone)]
pub struct UserBrief {
    pub id: Uuid,
    pub name: String,
    pub role: String,
    pub email: String,
}

impl From<UserRecord> for UserBrief {
    fn from(u: UserRecord) -> Self {
        Self {
            id: u.id,
            name: u.name,
            role: u.role,
            email: u.email,
        }
    }
}

/// Vendor `AccessGrantModel` (`models/access_grants.py:47-56`); `created_at` seconds
/// (`:371`, `:446`, `:510`).
#[derive(Debug, Serialize, Clone)]
pub struct AccessGrantResponse {
    pub id: Uuid,
    pub resource_type: String,
    pub resource_id: String,
    pub principal_type: String,
    pub principal_id: String,
    pub permission: String,
    pub created_at: i64,
}

impl From<AccessGrantRecord> for AccessGrantResponse {
    fn from(r: AccessGrantRecord) -> Self {
        Self {
            id: r.id,
            resource_type: r.resource_type,
            resource_id: r.resource_id.to_string(),
            principal_type: r.principal_type,
            principal_id: r.principal_id,
            permission: r.permission,
            created_at: r.created_at.timestamp(),
        }
    }
}

/// `KnowledgeModel` fields (`models/knowledge.py:83-97`); timestamps Unix SECONDS.
#[derive(Debug, Serialize, Clone)]
pub struct KnowledgeBaseDto {
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub description: String,
    pub meta: Option<Value>,
    pub access_grants: Vec<AccessGrantResponse>,
    pub created_at: i64,
    pub updated_at: i64,
}

impl KnowledgeBaseDto {
    #[must_use]
    pub fn new(record: &KnowledgeRecord, grants: Vec<AccessGrantRecord>) -> Self {
        Self {
            id: record.id,
            user_id: record.user_id,
            name: record.name.clone(),
            description: record.description.clone(),
            meta: record.meta.clone(),
            access_grants: grants.into_iter().map(Into::into).collect(),
            created_at: record.created_at.timestamp(),
            updated_at: record.updated_at.timestamp(),
        }
    }
}

/// `KnowledgeResponse` (`models/knowledge.py:156-157`): `files` is null on the
/// create/update/reset paths.
#[derive(Debug, Serialize)]
pub struct KnowledgeResponse {
    #[serde(flatten)]
    pub knowledge: KnowledgeBaseDto,
    pub files: Option<Vec<Value>>,
}

#[derive(Debug, Serialize)]
pub struct FileMetadataResponse {
    pub id: Uuid,
    pub hash: Option<String>,
    pub meta: Option<Value>,
    pub created_at: i64,
    pub updated_at: i64,
}

impl From<&FileRecord> for FileMetadataResponse {
    fn from(f: &FileRecord) -> Self {
        Self {
            id: f.id,
            hash: f.hash.clone(),
            meta: f.meta.clone(),
            created_at: f.created_at.timestamp(),
            updated_at: f.updated_at.timestamp(),
        }
    }
}

/// `KnowledgeFilesResponse` (`routers/knowledge.py:1133-1135`), plus the optional
/// `warnings` payload the batch-add route builds (`:2327-2331`).
#[derive(Debug, Serialize)]
pub struct KnowledgeFilesResponse {
    #[serde(flatten)]
    pub knowledge: KnowledgeBaseDto,
    pub files: Option<Vec<FileMetadataResponse>>,
    pub write_access: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warnings: Option<Value>,
}

impl KnowledgeFilesResponse {
    #[must_use]
    pub fn new(
        knowledge: &KnowledgeRecord,
        grants: Vec<AccessGrantRecord>,
        files: Option<Vec<FileMetadataResponse>>,
        write_access: bool,
    ) -> Self {
        Self {
            knowledge: KnowledgeBaseDto::new(knowledge, grants),
            files,
            write_access,
            warnings: None,
        }
    }
}

/// `KnowledgeAccessResponse` (`routers/knowledge.py:138-139`).
#[derive(Debug, Serialize)]
pub struct KnowledgeAccessResponse {
    #[serde(flatten)]
    pub knowledge: KnowledgeBaseDto,
    pub user: Option<UserBrief>,
    pub file_count: Option<i64>,
    pub write_access: bool,
}

#[derive(Debug, Serialize)]
pub struct KnowledgeAccessListResponse {
    pub items: Vec<KnowledgeAccessResponse>,
    pub total: i64,
}

/// `KnowledgeDirectoryModel` (`models/knowledge.py:132-142`).
#[derive(Debug, Serialize)]
pub struct KnowledgeDirectoryModel {
    pub id: Uuid,
    pub knowledge_id: Uuid,
    pub parent_id: Option<Uuid>,
    pub name: String,
    pub user_id: Uuid,
    pub created_at: i64,
    pub updated_at: i64,
}

impl From<KnowledgeDirectoryRecord> for KnowledgeDirectoryModel {
    fn from(d: KnowledgeDirectoryRecord) -> Self {
        Self {
            id: d.id,
            knowledge_id: d.knowledge_id,
            parent_id: d.parent_id,
            name: d.name,
            user_id: d.user_id,
            created_at: d.created_at.timestamp(),
            updated_at: d.updated_at.timestamp(),
        }
    }
}

/// `FileUserResponse` (`models/knowledge.py:176-181`).
#[derive(Debug, Serialize)]
pub struct FileUserResponse {
    #[serde(flatten)]
    pub file: FileResponse,
    pub directory_id: Option<Uuid>,
    pub directory_path: String,
    pub has_original: bool,
    pub user: Option<UserBrief>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub collection: Option<KnowledgeBaseDto>,
}

/// `KnowledgeFileListResponse` (`models/knowledge.py:188-192`).
#[derive(Debug, Serialize)]
pub struct KnowledgeFileListResponse {
    pub items: Vec<FileUserResponse>,
    pub directories: Vec<KnowledgeDirectoryModel>,
    pub breadcrumbs: Vec<KnowledgeDirectoryModel>,
    pub total: i64,
}

#[derive(Debug, Serialize)]
pub struct KnowledgeOwnerItem {
    pub id: Uuid,
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    pub page: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    pub query: Option<String>,
    pub view_option: Option<String>,
    pub source: Option<String>,
    pub permission: Option<String>,
    pub page: Option<i64>,
    pub order_by: Option<String>,
    pub direction: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SearchFilesQuery {
    pub query: Option<String>,
    pub include_content: Option<bool>,
    pub page: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct GetFilesQuery {
    pub query: Option<String>,
    pub include_content: Option<bool>,
    pub view_option: Option<String>,
    pub order_by: Option<String>,
    pub direction: Option<String>,
    pub directory_id: Option<String>,
    pub page: Option<i64>,
    pub limit: Option<i64>,
}

/// Vendor `KnowledgeMeta` (`models/knowledge.py:164-166`): positive limits.
#[derive(Debug, Serialize, Deserialize)]
pub struct KnowledgeMeta {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_file_count: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_file_size: Option<i64>,
}

/// Vendor `KnowledgeForm` (`models/knowledge.py:169-173`).
#[derive(Debug, Deserialize)]
pub struct KnowledgeForm {
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub access_grants: Option<Vec<Value>>,
    #[serde(default)]
    pub meta: Option<KnowledgeMeta>,
}

/// Vendor `KnowledgeFileIdForm` (`routers/knowledge.py:1559-1561`).
#[derive(Debug, Deserialize)]
pub struct KnowledgeFileIdForm {
    pub file_id: String,
    #[serde(default)]
    pub directory_id: Option<String>,
}

/// Vendor `KnowledgeAccessGrantsForm` (`routers/knowledge.py:1255-1256`).
#[derive(Debug, Deserialize)]
pub struct AccessGrantsForm {
    pub access_grants: Vec<Value>,
}

/// Vendor `KnowledgeUploadValidationForm` (`routers/knowledge.py:1533-1536`).
#[derive(Debug, Deserialize)]
pub struct ValidateUploadForm {
    pub count: i64,
    #[serde(default)]
    pub file_size: Option<i64>,
    #[serde(default)]
    pub removed_file_ids: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct DirectoryCreateForm {
    pub name: String,
    #[serde(default)]
    pub parent_id: Option<String>,
}

#[allow(clippy::option_option)]
fn double_option<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Option<String>>, D::Error> {
    Option::<String>::deserialize(d).map(Some)
}

/// Vendor `KnowledgeDirectoryUpdateForm` (`routers/knowledge.py:2395-2397`):
/// omitted or `"__unset__"` leaves the parent alone, `null` moves to root.
#[derive(Debug, Deserialize)]
pub struct DirectoryUpdateForm {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    #[allow(clippy::option_option)]
    pub parent_id: Option<Option<String>>,
}

/// Vendor `KnowledgeFileMoveForm` (`routers/knowledge.py:2400-2402`).
#[derive(Debug, Deserialize)]
pub struct FileMoveForm {
    pub file_id: String,
    #[serde(default)]
    pub directory_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RemoveFileQuery {
    pub delete_file: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct ResetQuery {
    pub include_directories: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct PendingQuery {
    pub stream: Option<bool>,
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = |b: u8| match b {
                    b'0'..=b'9' => Some(b - b'0'),
                    b'a'..=b'f' => Some(b - b'a' + 10),
                    b'A'..=b'F' => Some(b - b'A' + 10),
                    _ => None,
                };
                if let (Some(hi), Some(lo)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                    out.push(hi * 16 + lo);
                    i += 3;
                } else {
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Repeated query keys (`owner_ids=a&owner_ids=b`) are not decoded into `Vec` by
/// `serde_urlencoded`, so the raw query is scanned directly.
#[must_use]
pub(crate) fn extract_query_values(raw: Option<&str>, key: &str) -> Vec<String> {
    raw.unwrap_or("")
        .split('&')
        .filter(|pair| !pair.is_empty())
        .filter_map(|pair| {
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            (percent_decode(k) == key).then(|| percent_decode(v))
        })
        .collect()
}
