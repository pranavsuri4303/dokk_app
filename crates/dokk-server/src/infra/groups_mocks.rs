#![allow(missing_docs)]
use std::collections::HashMap;
use std::sync::Mutex;

use async_trait::async_trait;
use chrono::Utc;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::access_grants::normalize_grants;
use crate::store::{
    AccessGrantInput, AccessGrantRecord, AccessGrantStore, GroupRecord, GroupStore, GroupSummary,
    GroupUpdate,
};

#[derive(Default)]
struct GroupState {
    groups: HashMap<Uuid, GroupRecord>,
    members: Vec<(Uuid, Uuid)>,
}

#[derive(Default)]
pub struct MockGroupStore {
    state: Mutex<GroupState>,
}

impl MockGroupStore {
    fn ancestors(state: &GroupState, group_id: Uuid) -> Vec<Uuid> {
        let mut out = Vec::new();
        let mut cur = Some(group_id);
        while let Some(id) = cur {
            if out.contains(&id) {
                break;
            }
            let Some(group) = state.groups.get(&id) else {
                break;
            };
            out.push(id);
            cur = group.parent_group_id;
        }
        out
    }

    fn is_member(state: &GroupState, group_id: Uuid, user_id: Uuid) -> bool {
        state
            .members
            .iter()
            .filter(|(_, user)| *user == user_id)
            .any(|(gid, _)| Self::ancestors(state, *gid).contains(&group_id))
    }

    fn count(state: &GroupState, group_id: Uuid) -> i64 {
        let n = state.members.iter().filter(|(g, _)| *g == group_id).count();
        i64::try_from(n).unwrap_or(i64::MAX)
    }
}

#[async_trait]
impl GroupStore for MockGroupStore {
    async fn list_groups(&self, member_id: Option<Uuid>) -> Result<Vec<GroupSummary>, ServerError> {
        let state = self.state.lock().unwrap();
        let mut list: Vec<GroupSummary> = state
            .groups
            .values()
            .filter(|g| member_id.is_none_or(|uid| Self::is_member(&state, g.id, uid)))
            .map(|g| GroupSummary {
                group: g.clone(),
                member_count: Self::count(&state, g.id),
            })
            .collect();
        list.sort_by(|a, b| {
            b.group
                .updated_at
                .cmp(&a.group.updated_at)
                .then(a.group.id.cmp(&b.group.id))
        });
        Ok(list)
    }

    async fn get_group(&self, id: Uuid) -> Result<Option<GroupRecord>, ServerError> {
        Ok(self.state.lock().unwrap().groups.get(&id).cloned())
    }

    async fn create_group(&self, record: GroupRecord) -> Result<GroupRecord, ServerError> {
        self.state
            .lock()
            .unwrap()
            .groups
            .insert(record.id, record.clone());
        Ok(record)
    }

    async fn update_group(
        &self,
        id: Uuid,
        update: GroupUpdate,
    ) -> Result<GroupRecord, ServerError> {
        let mut state = self.state.lock().unwrap();
        let group = state
            .groups
            .get_mut(&id)
            .ok_or_else(|| ServerError::NotFound("group not found".into()))?;
        group.name = update.name;
        group.description = update.description;
        if let Some(parent) = update.parent_group_id {
            group.parent_group_id = parent;
        }
        if let Some(permissions) = update.permissions {
            group.permissions = Some(permissions);
        }
        group.updated_at = Utc::now();
        Ok(group.clone())
    }

    async fn delete_group(&self, id: Uuid) -> Result<bool, ServerError> {
        let mut state = self.state.lock().unwrap();
        let Some(group) = state.groups.remove(&id) else {
            return Ok(false);
        };
        let now = Utc::now();
        for child in state.groups.values_mut() {
            if child.parent_group_id == Some(id) {
                child.parent_group_id = group.parent_group_id;
                child.updated_at = now;
            }
        }
        state.members.retain(|(gid, _)| *gid != id);
        Ok(true)
    }

    async fn list_member_ids(&self, group_id: Uuid) -> Result<Vec<Uuid>, ServerError> {
        let state = self.state.lock().unwrap();
        Ok(state
            .members
            .iter()
            .filter(|(gid, _)| *gid == group_id)
            .map(|(_, uid)| *uid)
            .collect())
    }

    async fn add_members(
        &self,
        group_id: Uuid,
        user_ids: &[Uuid],
    ) -> Result<GroupRecord, ServerError> {
        let mut state = self.state.lock().unwrap();
        if !state.groups.contains_key(&group_id) {
            return Err(ServerError::NotFound("group not found".into()));
        }
        if !user_ids.is_empty() {
            for uid in user_ids {
                if !state.members.contains(&(group_id, *uid)) {
                    state.members.push((group_id, *uid));
                }
            }
            if let Some(group) = state.groups.get_mut(&group_id) {
                group.updated_at = Utc::now();
            }
        }
        Ok(state.groups[&group_id].clone())
    }

    async fn remove_members(
        &self,
        group_id: Uuid,
        user_ids: &[Uuid],
    ) -> Result<GroupRecord, ServerError> {
        let mut state = self.state.lock().unwrap();
        let mut group = state
            .groups
            .get(&group_id)
            .cloned()
            .ok_or_else(|| ServerError::NotFound("group not found".into()))?;
        state
            .members
            .retain(|(gid, uid)| *gid != group_id || !user_ids.contains(uid));
        group.updated_at = Utc::now();
        if let Some(slot) = state.groups.get_mut(&group_id) {
            slot.updated_at = group.updated_at;
        }
        Ok(group)
    }

    async fn member_count(&self, group_id: Uuid) -> Result<i64, ServerError> {
        Ok(Self::count(&self.state.lock().unwrap(), group_id))
    }

    async fn ancestor_ids(&self, group_id: Uuid) -> Result<Vec<Uuid>, ServerError> {
        Ok(Self::ancestors(&self.state.lock().unwrap(), group_id))
    }

    async fn user_is_member(&self, group_id: Uuid, user_id: Uuid) -> Result<bool, ServerError> {
        Ok(Self::is_member(
            &self.state.lock().unwrap(),
            group_id,
            user_id,
        ))
    }
}

#[derive(Default)]
pub struct MockAccessGrantStore {
    grants: Mutex<HashMap<Uuid, AccessGrantRecord>>,
}

#[async_trait]
impl AccessGrantStore for MockAccessGrantStore {
    async fn list_grants(
        &self,
        resource_type: &str,
        resource_id: Uuid,
    ) -> Result<Vec<AccessGrantRecord>, ServerError> {
        let mut out: Vec<_> = self
            .grants
            .lock()
            .unwrap()
            .values()
            .filter(|g| g.resource_type == resource_type && g.resource_id == resource_id)
            .cloned()
            .collect();
        out.sort_by(|a, b| a.created_at.cmp(&b.created_at).then(a.id.cmp(&b.id)));
        Ok(out)
    }

    async fn replace_grants(
        &self,
        resource_type: &str,
        resource_id: Uuid,
        grants: Vec<AccessGrantInput>,
    ) -> Result<Vec<AccessGrantRecord>, ServerError> {
        let normalized = normalize_grants(grants);
        let mut map = self.grants.lock().unwrap();
        map.retain(|_, g| !(g.resource_type == resource_type && g.resource_id == resource_id));
        let now = Utc::now();
        let mut created = Vec::with_capacity(normalized.len());
        for input in normalized {
            let record = AccessGrantRecord {
                id: Uuid::now_v7(),
                resource_type: resource_type.to_string(),
                resource_id,
                principal_type: input.principal_type,
                principal_id: input.principal_id,
                permission: input.permission,
                created_at: now,
            };
            map.insert(record.id, record.clone());
            created.push(record);
        }
        Ok(created)
    }

    async fn delete_grants_for_principal(
        &self,
        principal_type: &str,
        principal_id: &str,
    ) -> Result<u64, ServerError> {
        let mut map = self.grants.lock().unwrap();
        let before = map.len();
        map.retain(|_, g| !(g.principal_type == principal_type && g.principal_id == principal_id));
        Ok(u64::try_from(before - map.len()).unwrap_or(u64::MAX))
    }
}
