import { apiJson } from "./http";
import type { ModelListItem, ModelSummary } from "./types";

export const MODELS_PATH = "/api/v1/models";

export async function listModels(
    token: string,
    signal?: AbortSignal,
): Promise<ModelSummary[]> {
    const response = await apiJson<{ data: ModelListItem[] }>(MODELS_PATH, {
        token,
        signal,
    });
    const items = Array.isArray(response.data) ? response.data : [];
    return items.map((model) => ({
        id: model.id,
        name: model.name?.trim() ? model.name : model.id,
    }));
}
