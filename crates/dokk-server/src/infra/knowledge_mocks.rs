#![allow(missing_docs)]
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use chrono::Utc;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::knowledge::{
    matches_filter, page_bounds, parent_chain_contains, visible_for, DirectoryDeleteOutcome,
    KnowledgeDirectoryRecord, KnowledgeFileLink, KnowledgeListItem, KnowledgeListQuery,
    KnowledgeRecord, KnowledgeScope, KnowledgeStore,
};
use crate::store::AccessGrantStore;

#[derive(Default)]
struct State {
    knowledge: HashMap<Uuid, KnowledgeRecord>,
    links: HashMap<Uuid, KnowledgeFileLink>,
    directories: HashMap<Uuid, KnowledgeDirectoryRecord>,
}

pub struct MockKnowledgeStore {
    state: Mutex<State>,
    grants: Arc<dyn AccessGrantStore>,
}

impl MockKnowledgeStore {
    pub fn new(grants: Arc<dyn AccessGrantStore>) -> Self {
        Self {
            state: Mutex::new(State::default()),
            grants,
        }
    }
}

#[async_trait]
impl KnowledgeStore for MockKnowledgeStore {
    async fn get_knowledge(&self, id: Uuid) -> Result<Option<KnowledgeRecord>, ServerError> {
        Ok(self.state.lock().unwrap().knowledge.get(&id).cloned())
    }

    async fn create_knowledge(
        &self,
        record: KnowledgeRecord,
    ) -> Result<KnowledgeRecord, ServerError> {
        self.state
            .lock()
            .unwrap()
            .knowledge
            .insert(record.id, record.clone());
        Ok(record)
    }

    async fn update_knowledge(
        &self,
        id: Uuid,
        name: &str,
        description: &str,
        meta: Option<serde_json::Value>,
    ) -> Result<Option<KnowledgeRecord>, ServerError> {
        let mut state = self.state.lock().unwrap();
        let Some(k) = state.knowledge.get_mut(&id) else {
            return Ok(None);
        };
        k.name = name.to_string();
        k.description = description.to_string();
        if meta.is_some() {
            k.meta = meta;
        }
        k.updated_at = Utc::now();
        Ok(Some(k.clone()))
    }

    async fn touch_knowledge(&self, id: Uuid) -> Result<(), ServerError> {
        let mut state = self.state.lock().unwrap();
        if let Some(k) = state.knowledge.get_mut(&id) {
            k.updated_at = Utc::now();
        }
        Ok(())
    }

    async fn delete_knowledge(&self, id: Uuid) -> Result<bool, ServerError> {
        let mut state = self.state.lock().unwrap();
        state.links.retain(|_, l| l.knowledge_id != id);
        state.directories.retain(|_, d| d.knowledge_id != id);
        Ok(state.knowledge.remove(&id).is_some())
    }

    async fn search_knowledge(
        &self,
        query: KnowledgeListQuery,
    ) -> Result<(Vec<KnowledgeListItem>, i64), ServerError> {
        let snapshot: Vec<KnowledgeRecord> = {
            let state = self.state.lock().unwrap();
            state.knowledge.values().cloned().collect()
        };
        let mut items = Vec::new();
        for k in snapshot {
            if !matches_filter(&k, &query.scope, &query.filter) {
                continue;
            }
            if !visible_for(
                self.grants.as_ref(),
                &k,
                &query.scope,
                query.filter.permission,
            )
            .await?
            {
                continue;
            }
            let file_count = self.count_files(k.id).await?;
            items.push(KnowledgeListItem {
                knowledge: k,
                file_count,
            });
        }
        let direction_asc = query.filter.direction.as_deref() == Some("asc");
        let order = query.filter.order_by.as_deref();
        items.sort_by(|a, b| {
            let ord = match order {
                Some("name") => a.knowledge.name.cmp(&b.knowledge.name),
                Some("created_at") => a.knowledge.created_at.cmp(&b.knowledge.created_at),
                _ => a.knowledge.updated_at.cmp(&b.knowledge.updated_at),
            };
            let ord = if direction_asc { ord } else { ord.reverse() };
            ord.then(a.knowledge.id.cmp(&b.knowledge.id))
        });
        let total = i64::try_from(items.len()).unwrap_or(i64::MAX);
        let (skip, limit) = page_bounds(query.skip, query.limit);
        Ok((items.into_iter().skip(skip).take(limit).collect(), total))
    }

    async fn list_owner_ids(&self, scope: &KnowledgeScope) -> Result<Vec<Uuid>, ServerError> {
        let snapshot: Vec<KnowledgeRecord> = {
            let state = self.state.lock().unwrap();
            state.knowledge.values().cloned().collect()
        };
        let mut owners = Vec::new();
        for k in snapshot {
            if visible_for(self.grants.as_ref(), &k, scope, None).await?
                && !owners.contains(&k.user_id)
            {
                owners.push(k.user_id);
            }
        }
        Ok(owners)
    }

    async fn count_files(&self, knowledge_id: Uuid) -> Result<i64, ServerError> {
        let state = self.state.lock().unwrap();
        Ok(i64::try_from(
            state
                .links
                .values()
                .filter(|l| l.knowledge_id == knowledge_id)
                .count(),
        )
        .unwrap_or(i64::MAX))
    }

    async fn add_file_link(
        &self,
        link: KnowledgeFileLink,
    ) -> Result<Option<KnowledgeFileLink>, ServerError> {
        let mut state = self.state.lock().unwrap();
        if state
            .links
            .values()
            .any(|l| l.knowledge_id == link.knowledge_id && l.file_id == link.file_id)
        {
            return Ok(None);
        }
        state.links.insert(link.id, link.clone());
        Ok(Some(link))
    }

    async fn get_file_link(
        &self,
        knowledge_id: Uuid,
        file_id: Uuid,
    ) -> Result<Option<KnowledgeFileLink>, ServerError> {
        let state = self.state.lock().unwrap();
        Ok(state
            .links
            .values()
            .find(|l| l.knowledge_id == knowledge_id && l.file_id == file_id)
            .cloned())
    }

    async fn remove_file_link(
        &self,
        knowledge_id: Uuid,
        file_id: Uuid,
    ) -> Result<bool, ServerError> {
        let mut state = self.state.lock().unwrap();
        let before = state.links.len();
        state
            .links
            .retain(|_, l| !(l.knowledge_id == knowledge_id && l.file_id == file_id));
        Ok(state.links.len() != before)
    }

    async fn list_file_links(
        &self,
        knowledge_id: Uuid,
    ) -> Result<Vec<KnowledgeFileLink>, ServerError> {
        let state = self.state.lock().unwrap();
        Ok(state
            .links
            .values()
            .filter(|l| l.knowledge_id == knowledge_id)
            .cloned()
            .collect())
    }

    async fn list_file_links_for(
        &self,
        knowledge_ids: &[Uuid],
    ) -> Result<Vec<KnowledgeFileLink>, ServerError> {
        let state = self.state.lock().unwrap();
        Ok(state
            .links
            .values()
            .filter(|l| knowledge_ids.contains(&l.knowledge_id))
            .cloned()
            .collect())
    }

    async fn remove_all_file_links(&self, knowledge_id: Uuid) -> Result<u64, ServerError> {
        let mut state = self.state.lock().unwrap();
        let before = state.links.len();
        state.links.retain(|_, l| l.knowledge_id != knowledge_id);
        Ok(u64::try_from(before - state.links.len()).unwrap_or(u64::MAX))
    }

    async fn set_file_directory(
        &self,
        knowledge_id: Uuid,
        file_id: Uuid,
        directory_id: Option<Uuid>,
    ) -> Result<bool, ServerError> {
        let mut state = self.state.lock().unwrap();
        let Some(link) = state
            .links
            .values_mut()
            .find(|l| l.knowledge_id == knowledge_id && l.file_id == file_id)
        else {
            return Ok(false);
        };
        link.directory_id = directory_id;
        link.updated_at = Utc::now();
        Ok(true)
    }

    async fn get_directory(
        &self,
        id: Uuid,
    ) -> Result<Option<KnowledgeDirectoryRecord>, ServerError> {
        Ok(self.state.lock().unwrap().directories.get(&id).cloned())
    }

    async fn create_directory(
        &self,
        record: KnowledgeDirectoryRecord,
    ) -> Result<Option<KnowledgeDirectoryRecord>, ServerError> {
        let mut state = self.state.lock().unwrap();
        let conflict = state.directories.values().any(|d| {
            d.knowledge_id == record.knowledge_id
                && d.parent_id == record.parent_id
                && d.name == record.name
        });
        if conflict {
            return Ok(None);
        }
        state.directories.insert(record.id, record.clone());
        Ok(Some(record))
    }

    async fn list_directories(
        &self,
        knowledge_id: Uuid,
    ) -> Result<Vec<KnowledgeDirectoryRecord>, ServerError> {
        let state = self.state.lock().unwrap();
        let mut out: Vec<_> = state
            .directories
            .values()
            .filter(|d| d.knowledge_id == knowledge_id)
            .cloned()
            .collect();
        out.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
        Ok(out)
    }

    async fn update_directory(
        &self,
        id: Uuid,
        name: Option<&str>,
        parent_id: Option<Option<Uuid>>,
    ) -> Result<Option<KnowledgeDirectoryRecord>, ServerError> {
        let mut state = self.state.lock().unwrap();
        let Some(current) = state.directories.get(&id).cloned() else {
            return Ok(None);
        };
        let new_parent = parent_id.unwrap_or(current.parent_id);
        let new_name = name.map_or(current.name.clone(), str::to_string);
        if new_parent.is_some() && parent_chain_contains(&state.directories, new_parent, id) {
            return Ok(None);
        }
        let conflict = state.directories.values().any(|d| {
            d.id != id
                && d.knowledge_id == current.knowledge_id
                && d.parent_id == new_parent
                && d.name == new_name
        });
        if conflict {
            return Ok(None);
        }
        let dir = state.directories.get_mut(&id).unwrap();
        dir.name = new_name;
        dir.parent_id = new_parent;
        dir.updated_at = Utc::now();
        Ok(Some(dir.clone()))
    }

    async fn delete_directory(
        &self,
        knowledge_id: Uuid,
        dir_id: Uuid,
        move_files: bool,
    ) -> Result<DirectoryDeleteOutcome, ServerError> {
        let mut state = self.state.lock().unwrap();
        let Some(root) = state.directories.get(&dir_id).cloned() else {
            return Ok(DirectoryDeleteOutcome::default());
        };
        if root.knowledge_id != knowledge_id {
            return Ok(DirectoryDeleteOutcome::default());
        }
        let mut subtree = vec![dir_id];
        let mut cursor = 0;
        while cursor < subtree.len() {
            let parent = subtree[cursor];
            for d in state.directories.values() {
                if d.knowledge_id == knowledge_id
                    && d.parent_id == Some(parent)
                    && !subtree.contains(&d.id)
                {
                    subtree.push(d.id);
                }
            }
            cursor += 1;
        }
        let mut file_ids = Vec::new();
        let now = Utc::now();
        if move_files {
            for link in state.links.values_mut() {
                if link.knowledge_id == knowledge_id
                    && link.directory_id.is_some_and(|d| subtree.contains(&d))
                {
                    link.directory_id = root.parent_id;
                    link.updated_at = now;
                }
            }
        } else {
            state.links.retain(|_, l| {
                let in_subtree = l.knowledge_id == knowledge_id
                    && l.directory_id.is_some_and(|d| subtree.contains(&d));
                if in_subtree {
                    file_ids.push(l.file_id);
                }
                !in_subtree
            });
        }
        state.directories.retain(|id, _| !subtree.contains(id));
        Ok(DirectoryDeleteOutcome {
            deleted: true,
            file_ids,
        })
    }

    async fn delete_all_directories(&self, knowledge_id: Uuid) -> Result<u64, ServerError> {
        let mut state = self.state.lock().unwrap();
        let before = state.directories.len();
        state
            .directories
            .retain(|_, d| d.knowledge_id != knowledge_id);
        Ok(u64::try_from(before - state.directories.len()).unwrap_or(u64::MAX))
    }
}
