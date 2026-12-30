//! `users` domain — admin user management and global config
//! (`docs/api/domains/users.json`, owned-server Wave C).

mod core;
mod types;

pub use core::UsersResource;
#[allow(unused_imports)]
pub use types::{
    UserAdminConfig, UserListEntry, UserListQuery, UserListResponse, UserRow, UserUpdateForm,
};

#[cfg(test)]
mod tests;
