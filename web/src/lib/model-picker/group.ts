import type { ModelSummary } from "$lib/api/types";
import type { ModelPickerSearchableModel } from "./search";

export type ModelPickerProvider = {
    key: string;
    label: string;
};

export function providerKeyFromId(id: string): string {
    const colon = id.indexOf(":");
    return colon > 0 ? id.slice(0, colon) : "";
}

export function providerLabel(key: string): string {
    return key.length > 0 ? key : "Other";
}

export function providerInitial(key: string): string {
    const label = providerLabel(key);
    return label.slice(0, 1).toUpperCase();
}

export function listProviders(
    models: readonly ModelSummary[],
): ModelPickerProvider[] {
    const seen = new Set<string>();
    const providers: ModelPickerProvider[] = [];
    for (const model of models) {
        const key = providerKeyFromId(model.id);
        if (seen.has(key)) continue;
        seen.add(key);
        providers.push({ key, label: providerLabel(key) });
    }
    return providers;
}

export function modelsForProvider(
    models: readonly ModelSummary[],
    providerKey: string,
): ModelSummary[] {
    return models.filter(
        (model) => providerKeyFromId(model.id) === providerKey,
    );
}

export function toSearchableModel(
    model: ModelSummary,
): ModelPickerSearchableModel {
    const provider = providerKeyFromId(model.id);
    const label = providerLabel(provider);
    return {
        name: model.name || model.id,
        slug: model.id,
        driverKind: provider || label,
        providerDisplayName: label,
    };
}

export function modelDisplayName(model: ModelSummary): string {
    return model.name || model.id;
}
