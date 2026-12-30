import { apiJson, apiRequest } from "./http";
import type {
    WorkspaceFileStat,
    WorkspaceFileText,
    WorkspaceFilesListing,
    WorkspaceFilesSearchRequest,
    WorkspaceFilesSearchResult,
    WorkspaceView,
} from "./types";

export const WORKSPACES_PATH = "/api/v1/workspaces";

export interface ListFilesParams {
    path?: string;
    hidden?: boolean;
    respectIgnore?: boolean;
}

export interface ReadTextParams {
    path: string;
    offset?: number;
    limit?: number;
}

export interface ReadRawParams {
    path: string;
    offset?: number;
    length?: number;
}

function workspaceBase(id: string): string {
    return `${WORKSPACES_PATH}/${encodeURIComponent(id)}`;
}

function queryString(params: Record<string, string>): string {
    const search = new URLSearchParams(params).toString();
    return search ? `?${search}` : "";
}

interface WorkspaceWire {
    id: string;
    title: string;
    path: string;
    sessionIds?: string[];
    environment?: {
        resources?: Array<{ path: string }>;
    };
}

function toView(workspace: WorkspaceWire): WorkspaceView {
    return {
        id: workspace.id,
        title: workspace.title,
        path: workspace.path,
        sessionIds: Array.isArray(workspace.sessionIds)
            ? workspace.sessionIds
            : [],
        resources: (workspace.environment?.resources ?? []).map(
            (resource) => resource.path,
        ),
    };
}

/** `GET /api/v1/workspaces` — normalized to the panel's `WorkspaceView[]`. */
export async function listWorkspaces(
    token: string,
    signal?: AbortSignal,
): Promise<WorkspaceView[]> {
    const list = await apiJson<WorkspaceWire[]>(WORKSPACES_PATH, {
        token,
        signal,
    });
    return (Array.isArray(list) ? list : []).map(toView);
}

/** `GET /api/v1/workspaces/{id}/files` — one-level listing. */
export async function listFiles(
    token: string,
    workspaceId: string,
    params: ListFilesParams = {},
    signal?: AbortSignal,
): Promise<WorkspaceFilesListing> {
    const query: Record<string, string> = {};
    if (params.path !== undefined) query.path = params.path;
    if (params.hidden !== undefined) query.hidden = String(params.hidden);
    if (params.respectIgnore !== undefined)
        query.respectIgnore = String(params.respectIgnore);
    return apiJson<WorkspaceFilesListing>(
        `${workspaceBase(workspaceId)}/files${queryString(query)}`,
        { token, signal },
    );
}

/** `GET /api/v1/workspaces/{id}/file/stat`. */
export async function statFile(
    token: string,
    workspaceId: string,
    path: string,
    signal?: AbortSignal,
): Promise<WorkspaceFileStat> {
    return apiJson<WorkspaceFileStat>(
        `${workspaceBase(workspaceId)}/file/stat${queryString({ path })}`,
        { token, signal },
    );
}

/** `GET /api/v1/workspaces/{id}/file/text` — paged UTF-8 text window. */
export async function readFileText(
    token: string,
    workspaceId: string,
    params: ReadTextParams,
    signal?: AbortSignal,
): Promise<WorkspaceFileText> {
    const query: Record<string, string> = { path: params.path };
    if (params.offset !== undefined) query.offset = String(params.offset);
    if (params.limit !== undefined) query.limit = String(params.limit);
    return apiJson<WorkspaceFileText>(
        `${workspaceBase(workspaceId)}/file/text${queryString(query)}`,
        { token, signal },
    );
}

/** `GET /api/v1/workspaces/{id}/file/raw` — raw byte window as a Blob. */
export async function readFileRaw(
    token: string,
    workspaceId: string,
    params: ReadRawParams,
    signal?: AbortSignal,
): Promise<Blob> {
    const query: Record<string, string> = { path: params.path };
    if (params.offset !== undefined) query.offset = String(params.offset);
    if (params.length !== undefined) query.length = String(params.length);
    const response = await apiRequest(
        `${workspaceBase(workspaceId)}/file/raw${queryString(query)}`,
        { token, signal },
    );
    return response.blob();
}

/** `POST /api/v1/workspaces/{id}/files/search`. */
export async function searchFiles(
    token: string,
    workspaceId: string,
    body: WorkspaceFilesSearchRequest,
    signal?: AbortSignal,
): Promise<WorkspaceFilesSearchResult> {
    return apiJson<WorkspaceFilesSearchResult>(
        `${workspaceBase(workspaceId)}/files/search`,
        { method: "POST", token, body, signal },
    );
}
