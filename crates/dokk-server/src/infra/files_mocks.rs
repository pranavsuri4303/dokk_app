#![allow(missing_docs, clippy::missing_panics_doc, clippy::assert_is_empty)]
use async_trait::async_trait;
use chrono::Utc;
use std::collections::HashMap;
use std::sync::Mutex;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::files::{
    check_transition, glob_matches, meta_with_content, meta_with_error, meta_with_name,
};
use crate::store::{ContentStatus, FileRecord, FileStore};

#[derive(Debug, Default)]
pub struct MockFileStore {
    files: Mutex<HashMap<Uuid, FileRecord>>,
    blobs: Mutex<HashMap<Uuid, Vec<u8>>>,
}

impl MockFileStore {
    pub fn snapshot(&self, id: Uuid) -> Option<FileRecord> {
        self.files.lock().unwrap().get(&id).cloned()
    }
}

fn page<T>(items: Vec<T>, skip: i64, limit: i64) -> Vec<T> {
    let skip = usize::try_from(skip).unwrap_or(0);
    let limit = usize::try_from(limit).unwrap_or(0);
    items.into_iter().skip(skip).take(limit).collect()
}

#[async_trait]
impl FileStore for MockFileStore {
    async fn get_file(&self, id: Uuid) -> Result<Option<FileRecord>, ServerError> {
        Ok(self.files.lock().unwrap().get(&id).cloned())
    }

    async fn find_file_by_hash(
        &self,
        user_id: Uuid,
        hash: &str,
    ) -> Result<Option<FileRecord>, ServerError> {
        Ok(self
            .files
            .lock()
            .unwrap()
            .values()
            .filter(|f| f.user_id == user_id && f.hash.as_deref() == Some(hash))
            .max_by(|a, b| (a.updated_at, a.id).cmp(&(b.updated_at, b.id)))
            .cloned())
    }

    async fn list_files(
        &self,
        user_id: Option<Uuid>,
        skip: i64,
        limit: i64,
    ) -> Result<Vec<FileRecord>, ServerError> {
        let mut list: Vec<_> = self
            .files
            .lock()
            .unwrap()
            .values()
            .filter(|f| user_id.is_none_or(|u| f.user_id == u))
            .cloned()
            .collect();
        list.sort_by(|a, b| b.updated_at.cmp(&a.updated_at).then(b.id.cmp(&a.id)));
        Ok(page(list, skip, limit))
    }

    async fn count_files(&self, user_id: Option<Uuid>) -> Result<i64, ServerError> {
        let count = self
            .files
            .lock()
            .unwrap()
            .values()
            .filter(|f| user_id.is_none_or(|u| f.user_id == u))
            .count();
        Ok(i64::try_from(count).unwrap_or(i64::MAX))
    }

    async fn search_files(
        &self,
        user_id: Option<Uuid>,
        pattern: &str,
        skip: i64,
        limit: i64,
    ) -> Result<Vec<FileRecord>, ServerError> {
        let mut list: Vec<_> = self
            .files
            .lock()
            .unwrap()
            .values()
            .filter(|f| user_id.is_none_or(|u| f.user_id == u))
            .filter(|f| glob_matches(pattern, &f.filename))
            .cloned()
            .collect();
        list.sort_by(|a, b| b.created_at.cmp(&a.created_at).then(b.id.cmp(&a.id)));
        Ok(page(list, skip, limit))
    }

    async fn create_file(&self, record: FileRecord) -> Result<FileRecord, ServerError> {
        self.files.lock().unwrap().insert(record.id, record.clone());
        Ok(record)
    }

    async fn create_file_with_blob(
        &self,
        record: FileRecord,
        blob: &[u8],
    ) -> Result<FileRecord, ServerError> {
        self.blobs.lock().unwrap().insert(record.id, blob.to_vec());
        self.files.lock().unwrap().insert(record.id, record.clone());
        Ok(record)
    }

    async fn get_file_blob(&self, id: Uuid) -> Result<Option<Vec<u8>>, ServerError> {
        Ok(self.blobs.lock().unwrap().get(&id).cloned())
    }

    async fn set_file_content(
        &self,
        id: Uuid,
        content: Option<&str>,
    ) -> Result<Option<FileRecord>, ServerError> {
        let mut map = self.files.lock().unwrap();
        let Some(file) = map.get_mut(&id) else {
            return Ok(None);
        };
        file.meta = Some(meta_with_content(file.meta.as_ref(), content));
        file.updated_at = Utc::now();
        Ok(Some(file.clone()))
    }

    async fn rename_file(
        &self,
        id: Uuid,
        filename: &str,
    ) -> Result<Option<FileRecord>, ServerError> {
        let mut map = self.files.lock().unwrap();
        let Some(file) = map.get_mut(&id) else {
            return Ok(None);
        };
        let meta = meta_with_name(file.meta.as_ref(), filename);
        file.filename = filename.to_string();
        file.meta = Some(meta);
        file.updated_at = Utc::now();
        Ok(Some(file.clone()))
    }

    async fn update_content_status(
        &self,
        id: Uuid,
        status: ContentStatus,
        error: Option<&str>,
    ) -> Result<Option<FileRecord>, ServerError> {
        let mut map = self.files.lock().unwrap();
        let Some(file) = map.get_mut(&id) else {
            return Ok(None);
        };
        check_transition(file.content_status, status)?;
        let meta = meta_with_error(file.meta.as_ref(), error);
        file.content_status = status;
        file.meta = Some(meta);
        file.updated_at = Utc::now();
        Ok(Some(file.clone()))
    }

    async fn delete_file(&self, id: Uuid) -> Result<bool, ServerError> {
        self.blobs.lock().unwrap().remove(&id);
        Ok(self.files.lock().unwrap().remove(&id).is_some())
    }

    async fn delete_all_files(&self) -> Result<bool, ServerError> {
        self.files.lock().unwrap().clear();
        self.blobs.lock().unwrap().clear();
        Ok(true)
    }
}
