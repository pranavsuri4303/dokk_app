#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]
//! Resource route mounting: /api/v1 domain routes, merged by [`crate::app`].
//! Split out of app.rs to hold the 400-line cap as domains land (Phase R ratchet).

use axum::routing::{delete, get, patch, post};
use axum::Router;

/// Chats, models, completions, folders, pins, prompts, tools.
#[allow(clippy::too_many_lines)]
pub(crate) fn resource_routes() -> Router<crate::app::AppState> {
    use crate::chats::{routes as chat_routes, routes_extras};
    use crate::completions::routes as completion_routes;
    use crate::connections;
    use crate::folders;
    use crate::groups;
    use crate::models::routes as model_routes;
    use crate::pins;
    use crate::prompts;
    use crate::tools;

    Router::new()
        // Chat endpoints.
        .route("/api/v1/chats/", get(chat_routes::list_chats))
        .route("/api/v1/chats/list", get(chat_routes::list_chats))
        .route("/api/v1/chats/pinned", get(chat_routes::list_pinned))
        .route("/api/v1/chats/new", post(chat_routes::create_chat))
        .route(
            "/api/v1/chats/{id}",
            get(chat_routes::get_chat)
                .post(chat_routes::update_chat)
                .delete(chat_routes::delete_chat),
        )
        .route(
            "/api/v1/chats/{id}/pinned",
            get(routes_extras::get_pin_status),
        )
        .route("/api/v1/chats/{id}/pin", post(routes_extras::toggle_pin))
        .route(
            "/api/v1/chats/{id}/children",
            get(routes_extras::list_children),
        )
        .route(
            "/api/v1/chats/{id}/folder",
            post(routes_extras::move_to_folder),
        )
        .route(
            "/api/v1/chats/{id}/params",
            patch(routes_extras::update_params),
        )
        .route(
            "/api/v1/chats/{id}/tags",
            patch(routes_extras::update_tag_color),
        )
        // Model endpoints.
        .route("/api/v1/models", get(model_routes::list_available_models))
        .route("/api/v1/models/model", get(model_routes::get_model_by_id))
        .route("/api/v1/models/create", post(model_routes::create_model))
        .route(
            "/api/v1/models/model/update",
            post(model_routes::update_model),
        )
        .route(
            "/api/v1/models/model/delete",
            post(model_routes::delete_model),
        )
        .route(
            "/api/v1/models/model/toggle",
            post(model_routes::toggle_model),
        )
        // Completion endpoints.
        .route(
            "/api/chat/completions",
            post(completion_routes::chat_completions),
        )
        .route(
            "/api/v1/chat/completions",
            post(completion_routes::chat_completions),
        )
        // Model stub endpoints (R6 NotImplemented).
        .route(
            "/api/v1/models/list",
            get(model_routes::stub_not_implemented),
        )
        .route(
            "/api/v1/models/tags",
            get(model_routes::stub_not_implemented),
        )
        .route(
            "/api/v1/models/owners",
            get(model_routes::stub_not_implemented),
        )
        .route(
            "/api/v1/models/all",
            get(model_routes::stub_not_implemented),
        )
        .route(
            "/api/v1/models/base",
            get(model_routes::stub_not_implemented),
        )
        .route(
            "/api/v1/models/base/tags",
            get(model_routes::stub_not_implemented),
        )
        .route(
            "/api/v1/models/model/access/update",
            post(model_routes::stub_not_implemented),
        )
        .route(
            "/api/v1/models/model/history",
            get(model_routes::stub_not_implemented),
        )
        .route(
            "/api/v1/models/model/history/{history_id}",
            get(model_routes::stub_not_implemented),
        )
        .route(
            "/api/v1/models/model/history/{history_id}",
            delete(model_routes::stub_not_implemented),
        )
        .route(
            "/api/v1/models/model/update/version",
            post(model_routes::stub_not_implemented),
        )
        .route(
            "/api/v1/models/model/profile/image",
            get(model_routes::stub_not_implemented),
        )
        .route(
            "/api/v1/models/export",
            get(model_routes::stub_not_implemented),
        )
        .route(
            "/api/v1/models/import",
            post(model_routes::stub_not_implemented),
        )
        .route(
            "/api/v1/models/sync",
            post(model_routes::stub_not_implemented),
        )
        .route("/api/models", get(model_routes::list_available_models))
        .route("/api/models/base", get(model_routes::stub_not_implemented))
        .route(
            "/api/models/unload",
            post(model_routes::stub_not_implemented),
        )
        // Folder endpoints.
        .route(
            "/api/v1/folders",
            get(folders::routes::list_folders).post(folders::routes::create_folder),
        )
        .route(
            "/api/v1/folders/active",
            get(folders::routes::list_active_folders),
        )
        .route(
            "/api/v1/folders/{id}",
            get(folders::routes::get_folder).delete(folders::routes::delete_folder),
        )
        .route(
            "/api/v1/folders/{id}/update",
            post(folders::routes::update_folder),
        )
        .route(
            "/api/v1/folders/{id}/update/parent",
            post(folders::routes::update_folder_parent),
        )
        .route(
            "/api/v1/folders/{id}/update/expanded",
            post(folders::routes::update_folder_expanded),
        )
        .route(
            "/api/v1/folders/{id}/access/update",
            post(folders::extra::update_folder_access),
        )
        .route(
            "/api/v1/folders/{id}/shared/chats",
            get(folders::extra::list_folder_chats),
        )
        .route(
            "/api/v1/folders/{id}/read",
            post(folders::extra::mark_folder_read),
        )
        .route(
            "/api/v1/folders/{id}/view",
            get(folders::extra::get_folder_view).post(folders::extra::update_folder_view),
        )
        .route(
            "/api/v1/folders/{id}/automations",
            get(folders::extra::list_folder_automations),
        )
        .route(
            "/api/v1/folders/{id}/notes",
            get(folders::extra::list_folder_notes),
        )
        .route(
            "/api/v1/folders/{id}/library",
            get(folders::extra::list_folder_library),
        )
        .route(
            "/api/v1/folders/{id}/users",
            get(folders::extra::list_folder_participants),
        )
        .route(
            "/api/v1/folders/{id}/tags",
            get(folders::extra::list_folder_tag_counts),
        )
        .route(
            "/api/v1/folders/{id}/chats/{chat_id}/status",
            patch(folders::extra::set_folder_chat_status),
        )
        .route(
            "/api/v1/folders/{id}/chats/{chat_id}/priority",
            patch(folders::extra::set_folder_chat_priority),
        )
        // Pin endpoints.
        .route(
            "/api/v1/pins",
            get(pins::routes::list_pins).post(pins::routes::create_pin),
        )
        .route(
            "/api/v1/pins/{resource_type}/{resource_id}",
            delete(pins::routes::delete_pin),
        )
        // Prompt endpoints (vendor paths, prompts.json slice).
        .route("/api/v1/prompts", get(prompts::routes::list_prompts))
        .route("/api/v1/prompts/", get(prompts::routes::list_prompts))
        .route(
            "/api/v1/prompts/create",
            post(prompts::routes::create_prompt),
        )
        .route(
            "/api/v1/prompts/id/{prompt_id}",
            get(prompts::routes::get_prompt),
        )
        .route(
            "/api/v1/prompts/id/{prompt_id}/update",
            post(prompts::routes::update_prompt),
        )
        .route(
            "/api/v1/prompts/id/{prompt_id}/update/meta",
            post(prompts::routes::update_prompt_meta),
        )
        .route(
            "/api/v1/prompts/id/{prompt_id}/update/version",
            post(prompts::routes::set_prompt_version),
        )
        .route(
            "/api/v1/prompts/id/{prompt_id}/toggle",
            post(prompts::routes::toggle_prompt),
        )
        .route(
            "/api/v1/prompts/id/{prompt_id}/delete",
            delete(prompts::routes::delete_prompt),
        )
        .route(
            "/api/v1/prompts/id/{prompt_id}/history",
            get(prompts::routes::list_history),
        )
        .route(
            "/api/v1/prompts/id/{prompt_id}/history/{history_id}",
            get(prompts::routes::get_history_entry).delete(prompts::routes::delete_history_entry),
        )
        // Deferred prompt stubs (contracted, NotImplemented).
        .route(
            "/api/v1/prompts/list",
            get(prompts::routes::stub_prompt_list),
        )
        .route(
            "/api/v1/prompts/tags",
            get(prompts::routes::stub_prompt_tags),
        )
        .route(
            "/api/v1/prompts/owners",
            get(prompts::routes::stub_prompt_owners),
        )
        .route(
            "/api/v1/prompts/id/{prompt_id}/access/update",
            post(prompts::routes::stub_prompt_access),
        )
        .route(
            "/api/v1/prompts/id/{prompt_id}/history/diff",
            get(prompts::routes::stub_prompt_diff),
        )
        // Tool-server endpoints (vendor paths, tools.json slice).
        .route(
            "/api/v1/tools/servers",
            get(tools::routes::list_tool_servers).post(tools::routes::create_tool_server),
        )
        .route(
            "/api/v1/tools/servers/{id}",
            get(tools::routes::get_tool_server).delete(tools::routes::delete_tool_server),
        )
        .route(
            "/api/v1/tools/servers/{id}/update",
            post(tools::routes::update_tool_server),
        )
        // Provider connection endpoints (vendor paths, connections.json slice).
        .route(
            "/api/v1/connections",
            get(connections::routes::list_connections).post(connections::routes::create_connection),
        )
        .route(
            "/api/v1/connections/{id}",
            get(connections::routes::get_connection).delete(connections::routes::delete_connection),
        )
        .route(
            "/api/v1/connections/{id}/update",
            post(connections::routes::update_connection),
        )
        .route(
            "/api/v1/connections/{id}/models",
            get(connections::discovery::list_connection_models),
        )
        // Group endpoints (vendor paths, groups.json slice).
        .route("/api/v1/groups/", get(groups::routes::list_groups))
        .route("/api/v1/groups/create", post(groups::routes::create_group))
        .route("/api/v1/groups/id/{id}", get(groups::routes::get_group))
        .route(
            "/api/v1/groups/id/{id}/info",
            get(groups::routes::get_group_info),
        )
        .route(
            "/api/v1/groups/id/{id}/export",
            get(groups::routes::export_group),
        )
        .route(
            "/api/v1/groups/id/{id}/update",
            post(groups::routes::update_group),
        )
        .route(
            "/api/v1/groups/id/{id}/users/add",
            post(groups::routes::add_users),
        )
        .route(
            "/api/v1/groups/id/{id}/users/remove",
            post(groups::routes::remove_users),
        )
        .route(
            "/api/v1/groups/id/{id}/delete",
            delete(groups::routes::delete_group),
        )
        .route(
            "/api/v1/groups/id/{id}/users",
            post(groups::routes::list_group_users),
        )
        .route(
            "/api/v1/groups/id/{id}/preview",
            get(groups::routes::preview_group_access),
        )
        .route(
            "/api/v1/groups/id/{id}/members",
            get(groups::routes::inspect_group_members),
        )
        // Approval endpoints (approvals.json slice).
        .route(
            "/api/v1/approvals/pending",
            get(crate::approvals::routes::list_pending),
        )
        .route(
            "/api/v1/approvals/{id}/decide",
            post(crate::approvals::routes::decide_approval),
        )
        .route(
            "/api/v1/approvals/{id}",
            delete(crate::approvals::routes::cancel_approval),
        )
        // MCP servers (mcp.json slice).
        .merge(crate::mcp::routes::router())
        // Workspaces (workspaces.json slice).
        .merge(crate::workspaces::routes::router())
        // Workspace changes (workspace-changes.json slice).
        .merge(crate::workspace_changes::routes::router())
        // Workspace files (workspace-files.json slice).
        .merge(crate::workspace_files::routes::router())
        // Session search (search.json slice).
        .merge(crate::search::routes::router())
        // Session event log (sessions.json slice).
        .merge(crate::sessions::routes::router())
        // Compaction (compaction.json slice).
        .merge(crate::compaction::routes::router())
        // Aux models (aux-models.json slice).
        .merge(crate::aux_models::routes::router())
        // File endpoints (vendor paths, files.json slice; router carries the
        // multipart body limit).
        .merge(crate::files::routes::router())
        // Knowledge endpoints (vendor paths, knowledge.json slice).
        .merge(crate::knowledge::routes::router())
        // User-admin endpoints (vendor paths, users.json slice).
        .merge(crate::users::routes::router())
        // Config endpoints (vendor paths, configs.json slice; includes /api/config).
        .merge(crate::configs::routes::routes())
}
