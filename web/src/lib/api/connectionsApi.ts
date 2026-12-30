import { apiJson } from "./http";
import type {
    ConnectionModelsResponse,
    ConnectionResponse,
    CreateConnectionRequest,
    UpdateConnectionRequest,
} from "./types";

export const CONNECTIONS_PATH = "/api/v1/connections";

/** `GET /api/v1/connections` — the caller's connections, oldest first, keys never returned. */
export async function listConnections(
    token: string,
    signal?: AbortSignal,
): Promise<ConnectionResponse[]> {
    const data = await apiJson<ConnectionResponse[]>(CONNECTIONS_PATH, {
        token,
        signal,
    });
    return Array.isArray(data) ? data : [];
}

/** `POST /api/v1/connections` — key is write-only. */
export async function createConnection(
    token: string,
    body: CreateConnectionRequest,
    signal?: AbortSignal,
): Promise<ConnectionResponse> {
    return apiJson<ConnectionResponse>(CONNECTIONS_PATH, {
        method: "POST",
        token,
        body,
        signal,
    });
}

/** `GET /api/v1/connections/{id}` — one connection the caller owns. */
export async function getConnection(
    token: string,
    id: string,
    signal?: AbortSignal,
): Promise<ConnectionResponse> {
    return apiJson<ConnectionResponse>(`${CONNECTIONS_PATH}/${id}`, {
        token,
        signal,
    });
}

/** `POST /api/v1/connections/{id}/update` — omitted/null fields stay unchanged; key "" clears. */
export async function updateConnection(
    token: string,
    id: string,
    body: UpdateConnectionRequest,
    signal?: AbortSignal,
): Promise<ConnectionResponse> {
    return apiJson<ConnectionResponse>(`${CONNECTIONS_PATH}/${id}/update`, {
        method: "POST",
        token,
        body,
        signal,
    });
}

/** `DELETE /api/v1/connections/{id}` — returns bare JSON true. */
export async function deleteConnection(
    token: string,
    id: string,
    signal?: AbortSignal,
): Promise<boolean> {
    return apiJson<boolean>(`${CONNECTIONS_PATH}/${id}`, {
        method: "DELETE",
        token,
        signal,
    });
}

/** `GET /api/v1/connections/{id}/models` — discovery against the upstream endpoint. */
export async function listConnectionModels(
    token: string,
    id: string,
    signal?: AbortSignal,
): Promise<ConnectionModelsResponse> {
    return apiJson<ConnectionModelsResponse>(
        `${CONNECTIONS_PATH}/${id}/models`,
        { token, signal },
    );
}
