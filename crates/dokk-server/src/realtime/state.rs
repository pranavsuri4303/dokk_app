//! Per-sid identity registry and chat-room presence derivation.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use uuid::Uuid;

use crate::realtime::auth::SocketIdentity;
use crate::realtime::envelope::PresenceUser;

/// sid → verified identity, the `socketioxide`-local stand-in for the vendor
/// session pool (`socket/main.py:706-712`).
#[derive(Debug, Default)]
pub struct SocketSessions {
    sessions: Mutex<BTreeMap<String, SocketIdentity>>,
}

impl SocketSessions {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&self, sid: &str, identity: SocketIdentity) {
        self.lock().insert(sid.to_string(), identity);
    }

    #[must_use]
    pub fn get(&self, sid: &str) -> Option<SocketIdentity> {
        self.lock().get(sid).cloned()
    }

    pub fn remove(&self, sid: &str) -> Option<SocketIdentity> {
        self.lock().remove(sid)
    }

    /// Presence entries for the given room members: de-duplicated per user id,
    /// sorted by id (`socket/main.py:280-297`).
    #[must_use]
    pub fn presence(&self, sids: impl IntoIterator<Item = String>) -> Vec<PresenceUser> {
        let sessions = self.lock();
        let mut people: BTreeMap<Uuid, PresenceUser> = BTreeMap::new();
        for sid in sids {
            if let Some(identity) = sessions.get(&sid) {
                people
                    .entry(identity.user_id)
                    .or_insert_with(|| PresenceUser::new(identity.user_id, identity.name.clone()));
            }
        }
        people.into_values().collect()
    }

    fn lock(&self) -> MutexGuard<'_, BTreeMap<String, SocketIdentity>> {
        self.sessions.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
