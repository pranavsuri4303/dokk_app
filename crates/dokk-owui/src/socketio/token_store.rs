//! Shared access-token store (rule 2 rotation seam). Never echoes the token through `Debug` (R9).

use std::sync::{Arc, Mutex as StdMutex};

/// Cheap-to-clone token store; all clones see the same token.
#[derive(Clone, Default)]
pub struct TokenStore {
    token: Arc<StdMutex<Option<String>>>,
}

impl std::fmt::Debug for TokenStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TokenStore")
            .field("token", &self.get().map(|_| "<redacted>"))
            .finish()
    }
}

impl TokenStore {
    /// An empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Replace the stored token.
    #[allow(clippy::missing_panics_doc)]
    pub fn set(&self, token: &str) {
        *self.token.lock().expect("token store poisoned") = Some(token.to_string());
    }

    /// The latest token, if any.
    #[allow(clippy::missing_panics_doc)]
    #[must_use]
    pub fn get(&self) -> Option<String> {
        self.token.lock().expect("token store poisoned").clone()
    }

    /// Drop the stored token (hygiene on disconnect, R9).
    #[allow(clippy::missing_panics_doc)]
    pub fn clear(&self) {
        *self.token.lock().expect("token store poisoned") = None;
    }
}
