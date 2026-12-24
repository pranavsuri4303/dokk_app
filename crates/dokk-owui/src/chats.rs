//! Chat DAG types + flattener — extracted to `dokk-domain` (S1); API unchanged.
pub use dokk_domain::chats::{
    active_branch_ids, children_of, flatten_thread, ChatBody, ChatDoc, History, RawMessage,
};
