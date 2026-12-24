//! In-memory mock stores for `ChatStore` and `MessageStore`.
#![allow(clippy::doc_markdown)]
#![allow(missing_docs)]
use async_trait::async_trait;
use std::collections::HashMap;
use tokio::sync::Mutex as AsyncMutex;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{ChatListParams, ChatRecord, ChatStore, MessageRecord, MessageStore};

#[derive(Default)]
pub struct MockChatStore {
    chats: AsyncMutex<HashMap<Uuid, ChatRecord>>,
}

impl MockChatStore {
    pub async fn insert_chat(&self, chat: ChatRecord) {
        self.chats.lock().await.insert(chat.id, chat);
    }
}

#[async_trait]
impl ChatStore for MockChatStore {
    async fn create_chat(&self, chat: ChatRecord) -> Result<ChatRecord, ServerError> {
        self.chats.lock().await.insert(chat.id, chat.clone());
        Ok(chat)
    }

    async fn list_chats(
        &self,
        user_id: Uuid,
        params: ChatListParams,
    ) -> Result<Vec<ChatRecord>, ServerError> {
        let map = self.chats.lock().await;
        let mut chats: Vec<ChatRecord> = map
            .values()
            .filter(|c| c.user_id == user_id)
            .filter(|c| match params.status.as_deref() {
                Some("archived") => c.archived_at.is_some(),
                Some("all") => true,
                _ => c.archived_at.is_none(),
            })
            .filter(|c| {
                params.include_pinned.unwrap_or(false)
                    || c.meta.as_ref().and_then(|m| m.get("pinned")?.as_bool()) != Some(true)
            })
            .filter(|c| params.include_folders.unwrap_or(false) || c.folder_id.is_none())
            .cloned()
            .collect();
        let sort_dir = params.sort_dir.as_deref() == Some("asc");
        match params.sort_by.as_deref() {
            Some("title") => chats.sort_by(|a, b| {
                let cmp = a.title.cmp(&b.title);
                if sort_dir {
                    cmp
                } else {
                    cmp.reverse()
                }
            }),
            Some("created_at") => chats.sort_by(|a, b| {
                let cmp = a.created_at.cmp(&b.created_at);
                if sort_dir {
                    cmp
                } else {
                    cmp.reverse()
                }
            }),
            _ => chats.sort_by(|a, b| {
                let cmp = a.updated_at.cmp(&b.updated_at);
                if sort_dir {
                    cmp
                } else {
                    cmp.reverse()
                }
            }),
        }
        if let Some(page) = params.page {
            let limit = params.limit.unwrap_or(60).clamp(1, 60);
            let skip = usize::try_from((page - 1) * limit).unwrap_or(0);
            let take = usize::try_from(limit).unwrap_or(60);
            chats = chats.into_iter().skip(skip).take(take).collect();
        }
        Ok(chats)
    }

    async fn get_chat(&self, id: Uuid) -> Result<Option<ChatRecord>, ServerError> {
        Ok(self.chats.lock().await.get(&id).cloned())
    }

    async fn update_chat(
        &self,
        id: Uuid,
        chat: ChatRecord,
    ) -> Result<Option<ChatRecord>, ServerError> {
        let mut map = self.chats.lock().await;
        if let Some(existing) = map.get_mut(&id) {
            existing.title = chat.title;
            existing.chat = chat.chat;
            existing.current_message_id = chat.current_message_id;
            existing.folder_id = chat.folder_id;
            existing.meta = chat.meta;
            existing.updated_at = chat.updated_at;
            return Ok(Some(existing.clone()));
        }
        Ok(None)
    }

    async fn delete_chat(&self, id: Uuid) -> Result<bool, ServerError> {
        Ok(self.chats.lock().await.remove(&id).is_some())
    }

    async fn archive_chat(
        &self,
        id: Uuid,
        archived: bool,
    ) -> Result<Option<ChatRecord>, ServerError> {
        let mut map = self.chats.lock().await;
        if let Some(c) = map.get_mut(&id) {
            c.archived_at = if archived {
                Some(chrono::Utc::now())
            } else {
                None
            };
            return Ok(Some(c.clone()));
        }
        Ok(None)
    }

    async fn toggle_pin(&self, id: Uuid) -> Result<Option<ChatRecord>, ServerError> {
        let mut map = self.chats.lock().await;
        if let Some(c) = map.get_mut(&id) {
            let mut meta = c.meta.clone().unwrap_or(serde_json::json!({}));
            let pinned = meta
                .get("pinned")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false);
            meta["pinned"] = serde_json::Value::Bool(!pinned);
            c.meta = Some(meta);
            return Ok(Some(c.clone()));
        }
        Ok(None)
    }

    async fn set_folder(
        &self,
        id: Uuid,
        folder_id: Option<Uuid>,
    ) -> Result<Option<ChatRecord>, ServerError> {
        let mut map = self.chats.lock().await;
        if let Some(c) = map.get_mut(&id) {
            c.folder_id = folder_id;
            return Ok(Some(c.clone()));
        }
        Ok(None)
    }

    async fn list_children(&self, parent_id: Uuid) -> Result<Vec<ChatRecord>, ServerError> {
        let parent_str = parent_id.to_string();
        let map = self.chats.lock().await;
        let mut children: Vec<_> = map
            .values()
            .filter(|c| {
                c.meta.as_ref().and_then(|m| m.get("parent_id")?.as_str()) == Some(&parent_str)
            })
            .cloned()
            .collect();
        children.sort_by_key(|a| a.created_at);
        Ok(children)
    }
}

#[derive(Default)]
pub struct MockMessageStore {
    messages: AsyncMutex<HashMap<Uuid, Vec<MessageRecord>>>,
    by_id: AsyncMutex<HashMap<Uuid, MessageRecord>>,
}

impl MockMessageStore {
    pub async fn insert_message(&self, msg: MessageRecord) {
        self.by_id.lock().await.insert(msg.id, msg.clone());
        self.messages
            .lock()
            .await
            .entry(msg.chat_id)
            .or_default()
            .push(msg);
    }
}

#[async_trait]
impl MessageStore for MockMessageStore {
    async fn append_message(&self, msg: MessageRecord) -> Result<MessageRecord, ServerError> {
        self.insert_message(msg.clone()).await;
        Ok(msg)
    }

    async fn list_messages(&self, chat_id: Uuid) -> Result<Vec<MessageRecord>, ServerError> {
        Ok(self
            .messages
            .lock()
            .await
            .get(&chat_id)
            .cloned()
            .unwrap_or_default())
    }

    async fn get_message(&self, id: Uuid) -> Result<Option<MessageRecord>, ServerError> {
        Ok(self.by_id.lock().await.get(&id).cloned())
    }

    async fn update_message(
        &self,
        id: Uuid,
        content: Option<serde_json::Value>,
        done: Option<bool>,
    ) -> Result<Option<MessageRecord>, ServerError> {
        let mut map = self.by_id.lock().await;
        if let Some(m) = map.get_mut(&id) {
            if let Some(c) = content {
                m.content = Some(c);
            }
            if let Some(d) = done {
                m.done = Some(d);
            }
            m.updated_at = chrono::Utc::now();
            return Ok(Some(m.clone()));
        }
        Ok(None)
    }
}
