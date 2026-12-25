#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]
use std::collections::HashMap;

use axum::extract::{Query, RawQuery, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Json, Response};
use serde_json::json;
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::error::ServerError;
use crate::files::types::FileResponse;
use crate::knowledge::access::{directory_path, grants_for, scope_for, verified_user, PAGE_SIZE};
use crate::knowledge::retrieval::file_text;
use crate::knowledge::types::{
    extract_query_values, FileUserResponse, KnowledgeAccessListResponse, KnowledgeAccessResponse,
    KnowledgeBaseDto, KnowledgeFileListResponse, KnowledgeOwnerItem, ListQuery, SearchFilesQuery,
    SearchQuery, UserBrief,
};
use crate::store::knowledge::{
    has_write_access, KnowledgeDirectoryRecord, KnowledgeFilter, KnowledgeListItem,
    KnowledgeListQuery, KnowledgePermission, KnowledgeScope,
};
use crate::store::FileRecord;

async fn access_list(
    state: &AppState,
    query: KnowledgeListQuery,
) -> Result<KnowledgeAccessListResponse, ServerError> {
    let scope = query.scope.clone();
    let (items, total) = state.stores.knowledge.search_knowledge(query).await?;
    let mut responses = Vec::with_capacity(items.len());
    for item in items {
        let grants = grants_for(state, item.knowledge.id).await?;
        let owner = state.stores.users.get_user(item.knowledge.user_id).await?;
        let write_access = has_write_access(&item.knowledge, &grants, &scope);
        responses.push(KnowledgeAccessResponse {
            knowledge: KnowledgeBaseDto::new(&item.knowledge, grants),
            user: owner.map(UserBrief::from),
            file_count: Some(item.file_count),
            write_access,
        });
    }
    Ok(KnowledgeAccessListResponse {
        items: responses,
        total,
    })
}

async fn all_visible_knowledge(
    state: &AppState,
    scope: &KnowledgeScope,
) -> Result<Vec<KnowledgeListItem>, ServerError> {
    let mut out = Vec::new();
    let mut skip = 0_i64;
    loop {
        let query = KnowledgeListQuery {
            scope: scope.clone(),
            filter: KnowledgeFilter::default(),
            skip,
            limit: 500,
        };
        let (page, total) = state.stores.knowledge.search_knowledge(query).await?;
        let got = i64::try_from(page.len()).unwrap_or(0);
        out.extend(page);
        skip += 500;
        if skip >= total || got == 0 {
            break;
        }
    }
    Ok(out)
}

/// `GET /api/v1/knowledge/` — visible KBs, page of 30.
pub async fn list_knowledge(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(query): Query<ListQuery>,
) -> Result<Json<KnowledgeAccessListResponse>, ServerError> {
    let user = verified_user(&state, &auth).await?;
    let page = query.page.unwrap_or(1).max(1);
    let scope = scope_for(&state, &user).await?;
    let list = KnowledgeListQuery {
        scope,
        filter: KnowledgeFilter::default(),
        skip: (page - 1).saturating_mul(PAGE_SIZE),
        limit: PAGE_SIZE,
    };
    Ok(Json(access_list(&state, list).await?))
}

/// `GET /api/v1/knowledge/search` — whitelisted filters; >50 `owner_ids` → 422.
pub async fn search_knowledge(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(query): Query<SearchQuery>,
    RawQuery(raw): RawQuery,
) -> Result<Response, ServerError> {
    let user = verified_user(&state, &auth).await?;
    let owner_ids_raw = extract_query_values(raw.as_deref(), "owner_ids");
    if owner_ids_raw.len() > 50 {
        return Ok((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({"error": "Too many filters"})),
        )
            .into_response());
    }
    let owner_ids = owner_ids_raw
        .iter()
        .filter_map(|s| Uuid::parse_str(s).ok())
        .collect();
    let text = query.query.filter(|q| !q.is_empty());
    let mut owner_match_ids = Vec::new();
    if let Some(q) = text.as_deref() {
        let needle = q.to_lowercase();
        for u in state.stores.users.list_users().await? {
            if u.name.to_lowercase().contains(&needle) || u.email.to_lowercase().contains(&needle) {
                owner_match_ids.push(u.id);
            }
        }
    }
    let filter = KnowledgeFilter {
        query: text,
        owner_match_ids,
        view_option: query.view_option,
        source: query
            .source
            .filter(|s| matches!(s.as_str(), "local" | "external")),
        owner_ids,
        permission: match query.permission.as_deref() {
            Some("write") => Some(KnowledgePermission::Write),
            Some("read_only") => Some(KnowledgePermission::ReadOnly),
            _ => None,
        },
        order_by: query
            .order_by
            .filter(|o| matches!(o.as_str(), "name" | "created_at" | "updated_at")),
        direction: query
            .direction
            .filter(|d| matches!(d.as_str(), "asc" | "desc")),
    };
    let page = query.page.unwrap_or(1).max(1);
    let scope = scope_for(&state, &user).await?;
    let list = KnowledgeListQuery {
        scope,
        filter,
        skip: (page - 1).saturating_mul(PAGE_SIZE),
        limit: PAGE_SIZE,
    };
    Ok(Json(access_list(&state, list).await?).into_response())
}

/// `GET /api/v1/knowledge/owners` — owners of visible KBs, caller first.
pub async fn get_owners(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Vec<KnowledgeOwnerItem>>, ServerError> {
    let user = verified_user(&state, &auth).await?;
    let scope = scope_for(&state, &user).await?;
    let ids = state.stores.knowledge.list_owner_ids(&scope).await?;
    let mut owners = Vec::with_capacity(ids.len());
    for id in ids {
        if let Some(u) = state.stores.users.get_user(id).await? {
            owners.push(KnowledgeOwnerItem {
                id: u.id,
                name: u.name,
            });
        }
    }
    owners.sort_by_key(|o| o.name.to_lowercase());
    owners.sort_by_key(|o| o.id != user.id);
    Ok(Json(owners))
}

/// `GET /api/v1/knowledge/search/files` — files across readable KBs, page of 30.
pub async fn search_knowledge_files(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(query): Query<SearchFilesQuery>,
) -> Result<Json<KnowledgeFileListResponse>, ServerError> {
    let user = verified_user(&state, &auth).await?;
    let page = query.page.unwrap_or(1).max(1);
    let scope = scope_for(&state, &user).await?;
    let knowledge = all_visible_knowledge(&state, &scope).await?;
    let ids: Vec<Uuid> = knowledge.iter().map(|k| k.knowledge.id).collect();
    let links = state.stores.knowledge.list_file_links_for(&ids).await?;
    let needle = query.query.unwrap_or_default().trim().to_lowercase();
    let include_content = query.include_content.unwrap_or(false);
    let mut hits: Vec<(
        crate::store::knowledge::KnowledgeFileLink,
        FileRecord,
        crate::store::knowledge::KnowledgeRecord,
    )> = Vec::new();
    for link in links {
        let Some(file) = state.stores.files.get_file(link.file_id).await? else {
            continue;
        };
        if !needle.is_empty() {
            let name_hit = file.filename.to_lowercase().contains(&needle);
            let content_hit = include_content
                && file_text(&file).is_some_and(|t| t.to_lowercase().contains(&needle));
            if !name_hit && !content_hit {
                continue;
            }
        }
        let Some(kb) = knowledge
            .iter()
            .find(|k| k.knowledge.id == link.knowledge_id)
            .map(|k| k.knowledge.clone())
        else {
            continue;
        };
        hits.push((link, file, kb));
    }
    hits.sort_by(|a, b| {
        b.1.updated_at
            .cmp(&a.1.updated_at)
            .then(a.1.id.cmp(&b.1.id))
    });
    let total = i64::try_from(hits.len()).unwrap_or(i64::MAX);
    let skip = usize::try_from((page - 1).saturating_mul(PAGE_SIZE)).unwrap_or(0);
    let limit = usize::try_from(PAGE_SIZE).unwrap_or(30);
    let page_rows: Vec<_> = hits.into_iter().skip(skip).take(limit).collect();
    let mut dir_maps: HashMap<Uuid, HashMap<Uuid, KnowledgeDirectoryRecord>> = HashMap::new();
    let mut items = Vec::with_capacity(page_rows.len());
    for (link, file, kb) in page_rows {
        let dirs = if let Some(cached) = dir_maps.get(&kb.id) {
            cached.clone()
        } else {
            let list = state.stores.knowledge.list_directories(kb.id).await?;
            let map: HashMap<Uuid, KnowledgeDirectoryRecord> =
                list.into_iter().map(|d| (d.id, d)).collect();
            dir_maps.insert(kb.id, map.clone());
            map
        };
        let dir_path = link
            .directory_id
            .map(|d| directory_path(&dirs, d))
            .unwrap_or_default();
        let grants = grants_for(&state, kb.id).await?;
        let owner = state.stores.users.get_user(link.user_id).await?;
        items.push(FileUserResponse {
            file: FileResponse::from_record(&file, false),
            directory_id: link.directory_id,
            directory_path: dir_path,
            has_original: file.path.is_some(),
            user: owner.map(UserBrief::from),
            collection: Some(KnowledgeBaseDto::new(&kb, grants)),
        });
    }
    Ok(Json(KnowledgeFileListResponse {
        items,
        directories: Vec::new(),
        breadcrumbs: Vec::new(),
        total,
    }))
}
