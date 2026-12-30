import { apiJson } from "./http";
import type { WorkspaceChangeDiff, WorkspaceChanges } from "./types";

export const WORKSPACES_PATH = "/api/v1/workspaces";

export interface ListChangesParams {
    base?: string;
    includeUntracked?: boolean;
}

export interface ReadDiffParams {
    path: string;
    staged?: boolean;
    base?: string;
}

function workspaceBase(id: string): string {
    return `${WORKSPACES_PATH}/${encodeURIComponent(id)}`;
}

function queryString(params: Record<string, string>): string {
    const search = new URLSearchParams(params).toString();
    return search ? `?${search}` : "";
}

/** `GET /api/v1/workspaces/{id}/changes` — changed-file listing. */
export async function listChanges(
    token: string,
    workspaceId: string,
    params: ListChangesParams = {},
    signal?: AbortSignal,
): Promise<WorkspaceChanges> {
    const query: Record<string, string> = {};
    if (params.base !== undefined) query.base = params.base;
    if (params.includeUntracked !== undefined)
        query.includeUntracked = String(params.includeUntracked);
    return apiJson<WorkspaceChanges>(
        `${workspaceBase(workspaceId)}/changes${queryString(query)}`,
        { token, signal },
    );
}

/** `GET /api/v1/workspaces/{id}/changes/diff` — one file's unified diff. */
export async function readDiff(
    token: string,
    workspaceId: string,
    params: ReadDiffParams,
    signal?: AbortSignal,
): Promise<WorkspaceChangeDiff> {
    const query: Record<string, string> = { path: params.path };
    if (params.staged !== undefined) query.staged = String(params.staged);
    if (params.base !== undefined) query.base = params.base;
    return apiJson<WorkspaceChangeDiff>(
        `${workspaceBase(workspaceId)}/changes/diff${queryString(query)}`,
        { token, signal },
    );
}
