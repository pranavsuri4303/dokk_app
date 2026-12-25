//! Shared dependencies of the realtime handlers, projected from [`StoreSet`].

use std::fmt;
use std::sync::Arc;

use crate::app::StoreSet;
use crate::store::{ChatStore, CredentialStore, SessionStore, UserStore};

/// Narrow view of [`StoreSet`] used by CONNECT auth and `events:chat` access checks.
#[derive(Clone)]
pub struct RealtimeContext {
    pub users: Arc<dyn UserStore>,
    pub credentials: Arc<dyn CredentialStore>,
    pub sessions: Arc<dyn SessionStore>,
    pub chats: Arc<dyn ChatStore>,
    pub jwt_secret: String,
}

impl RealtimeContext {
    /// Project the shared [`StoreSet`] + JWT secret for [`super::build_socket_io`].
    #[must_use]
    pub fn from_stores(stores: &StoreSet, jwt_secret: impl Into<String>) -> Self {
        Self {
            users: stores.users.clone(),
            credentials: stores.credentials.clone(),
            sessions: stores.sessions.clone(),
            chats: stores.chats.clone(),
            jwt_secret: jwt_secret.into(),
        }
    }
}

impl fmt::Debug for RealtimeContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // R9: the JWT secret never appears in Debug output.
        f.debug_struct("RealtimeContext")
            .field("jwt_secret", &"<redacted>")
            .finish_non_exhaustive()
    }
}
