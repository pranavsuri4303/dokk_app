import { ApiError, describeError } from "../api/http";
import {
    createConnection,
    deleteConnection,
    listConnectionModels,
    listConnections,
    updateConnection,
} from "../api/connectionsApi";
import { createModel } from "../api/modelsApi";
import {
    PROVIDER_PRESETS,
    type ProviderPreset,
    presetById,
} from "../providers/catalog";
import type {
    ConnectionConfig,
    ConnectionKind,
    ConnectionResponse,
    CreateConnectionRequest,
    CreateModelRequest,
    DiscoveredModel,
} from "../api/types";
import { auth } from "./auth.svelte";
import { chat } from "./chat.svelte";

export type ConnectionsState = "idle" | "loading" | "error";
export type FormState = "idle" | "saving";

interface DiscoveryState {
    connectionId: string;
    models: DiscoveredModel[];
    truncated: boolean;
    state: "loading" | "ready" | "error";
    error: string | null;
}

/** Derive a routing prefix: config.prefix, else the preset id matched by URL. */
function suggestPrefix(connection: ConnectionResponse): string {
    const configured = connection.config?.prefix;
    if (typeof configured === "string" && configured.trim())
        return configured.trim();
    if (connection.kind === "ollama") return "ollama";
    return presetForConnection(connection)?.id ?? "custom";
}

function presetForConnection(
    connection: ConnectionResponse,
): ProviderPreset | undefined {
    return PROVIDER_PRESETS.find((preset) => preset.baseUrl === connection.url);
}

/**
 * Per-user provider connections state: list, create/edit/delete, upstream model
 * discovery, and the discovered-model → workspace-model add flow. API keys are
 * write-only — they are sent once and never retained in this store.
 */
class ConnectionsStore {
    open = $state(false);

    connections = $state<ConnectionResponse[]>([]);
    state = $state<ConnectionsState>("idle");
    error = $state<string | null>(null);
    deletingId = $state<string | null>(null);

    // Create/edit form.
    formOpen = $state(false);
    editingId = $state<string | null>(null);
    formState = $state<FormState>("idle");
    formError = $state<string | null>(null);
    presetId = $state("openai");
    label = $state("");
    url = $state("");
    key = $state("");
    prefix = $state("");

    // Upstream model discovery + selection.
    discoveringId = $state<string | null>(null);
    discovery = $state<DiscoveryState | null>(null);
    selected = $state<string[]>([]);
    discoveryPrefix = $state("");
    adding = $state(false);
    addError = $state<string | null>(null);
    conflicts = $state<string[]>([]);

    get currentPreset(): ProviderPreset | undefined {
        return presetById(this.presetId);
    }

    openPanel(): void {
        this.open = true;
        void this.load();
    }

    closePanel(): void {
        this.open = false;
        this.closeForm();
        this.closeDiscovery();
        this.error = null;
    }

    async load(): Promise<void> {
        this.state = "loading";
        this.error = null;
        try {
            const token = await auth.ensureFreshToken();
            this.connections = await listConnections(token);
            this.state = "idle";
        } catch (error) {
            if (error instanceof ApiError && error.status === 401)
                auth.markExpired();
            this.state = "error";
            this.error = describeError(error);
        }
    }

    /** Open the create form pre-filled from a provider preset. */
    openCreate(presetId: string): void {
        const preset = presetById(presetId) ?? PROVIDER_PRESETS[0];
        this.formOpen = true;
        this.editingId = null;
        this.presetId = preset.id;
        this.label = "";
        this.url = preset.baseUrl;
        this.key = "";
        this.prefix = preset.kind === "ollama" ? "" : preset.id;
        this.formState = "idle";
        this.formError = null;
    }

    /** Open the edit form pre-filled from an existing connection. */
    openEdit(connection: ConnectionResponse): void {
        this.formOpen = true;
        this.editingId = connection.id;
        this.presetId = presetForConnection(connection)?.id ?? "custom";
        this.label =
            typeof connection.config?.name === "string"
                ? connection.config.name
                : "";
        this.url = connection.url;
        this.key = "";
        this.prefix = suggestPrefix(connection);
        this.formState = "idle";
        this.formError = null;
    }

    closeForm(): void {
        this.formOpen = false;
        this.editingId = null;
        this.formState = "idle";
        this.formError = null;
        this.key = "";
    }

    async saveForm(): Promise<void> {
        const url = this.url.trim();
        if (!url) {
            this.formError = "Base URL is required.";
            return;
        }
        const config: ConnectionConfig = {};
        if (this.label.trim()) config.name = this.label.trim();
        if (this.prefix.trim()) config.prefix = this.prefix.trim();

        this.formState = "saving";
        this.formError = null;
        try {
            const token = await auth.ensureFreshToken();
            if (this.editingId === null) {
                const body: CreateConnectionRequest = {
                    kind: (this.currentPreset?.kind ??
                        "openai") as ConnectionKind,
                    url,
                    config: Object.keys(config).length ? config : null,
                };
                if (this.key.trim()) body.key = this.key.trim();
                await createConnection(token, body);
            } else {
                await updateConnection(token, this.editingId, {
                    url,
                    config: Object.keys(config).length ? config : null,
                    ...(this.key.trim() ? { key: this.key.trim() } : {}),
                });
            }
            await this.load();
            this.closeForm();
        } catch (error) {
            if (error instanceof ApiError && error.status === 401)
                auth.markExpired();
            this.formError = describeError(error);
        } finally {
            this.formState = "idle";
        }
    }

    /** Rotate the stored key to empty (server clears key_hash/ciphertext/hint). */
    async clearKey(connection: ConnectionResponse): Promise<void> {
        try {
            const token = await auth.ensureFreshToken();
            await updateConnection(token, connection.id, { key: "" });
            await this.load();
        } catch (error) {
            if (error instanceof ApiError && error.status === 401)
                auth.markExpired();
            this.error = describeError(error);
        }
    }

    async remove(connection: ConnectionResponse): Promise<void> {
        this.deletingId = connection.id;
        this.error = null;
        try {
            const token = await auth.ensureFreshToken();
            await deleteConnection(token, connection.id);
            this.connections = this.connections.filter(
                (item) => item.id !== connection.id,
            );
            if (this.discovery?.connectionId === connection.id)
                this.closeDiscovery();
        } catch (error) {
            if (error instanceof ApiError && error.status === 401)
                auth.markExpired();
            this.error = describeError(error);
        } finally {
            this.deletingId = null;
        }
    }

    async fetchModels(connection: ConnectionResponse): Promise<void> {
        this.discoveringId = connection.id;
        this.addError = null;
        this.conflicts = [];
        this.selected = [];
        this.discoveryPrefix = suggestPrefix(connection);
        this.discovery = {
            connectionId: connection.id,
            models: [],
            truncated: false,
            state: "loading",
            error: null,
        };
        try {
            const token = await auth.ensureFreshToken();
            const result = await listConnectionModels(token, connection.id);
            if (this.discovery?.connectionId !== connection.id) return;
            this.discovery = {
                connectionId: connection.id,
                models: result.models ?? [],
                truncated: result.truncated === true,
                state: "ready",
                error: null,
            };
        } catch (error) {
            if (error instanceof ApiError && error.status === 401)
                auth.markExpired();
            if (this.discovery?.connectionId !== connection.id) return;
            this.discovery = {
                connectionId: connection.id,
                models: [],
                truncated: false,
                state: "error",
                error: describeError(error),
            };
        } finally {
            this.discoveringId = null;
        }
    }

    closeDiscovery(): void {
        this.discovery = null;
        this.selected = [];
        this.discoveryPrefix = "";
        this.addError = null;
        this.conflicts = [];
        this.adding = false;
    }

    toggleSelected(id: string): void {
        this.selected = this.selected.includes(id)
            ? this.selected.filter((item) => item !== id)
            : [...this.selected, id];
    }

    selectAll(): void {
        const models = this.discovery?.models ?? [];
        this.selected = models.map((model) => model.id);
    }

    clearSelection(): void {
        this.selected = [];
    }

    /** Model id for a discovered model: `${prefix}:${id}` (openai) or `ollama:<name>`. */
    modelIdFor(connection: ConnectionResponse, discoveredId: string): string {
        if (connection.kind === "ollama") return discoveredId;
        const prefix = this.discoveryPrefix.trim() || "custom";
        if (discoveredId.startsWith(`${prefix}:`)) return discoveredId;
        return `${prefix}:${discoveredId}`;
    }

    async addSelectedModels(connection: ConnectionResponse): Promise<void> {
        const models = (this.discovery?.models ?? []).filter((model) =>
            this.selected.includes(model.id),
        );
        if (models.length === 0) return;
        this.adding = true;
        this.addError = null;
        this.conflicts = [];
        let added = 0;
        let failed = 0;
        try {
            const token = await auth.ensureFreshToken();
            for (const model of models) {
                const id = this.modelIdFor(connection, model.id);
                const body: CreateModelRequest = {
                    id,
                    name: model.name?.trim() ? model.name : model.id,
                    base_model_id: id,
                    meta: { connection_id: connection.id },
                };
                try {
                    await createModel(token, body);
                    added += 1;
                } catch (error) {
                    if (error instanceof ApiError && error.status === 409) {
                        this.conflicts = [...this.conflicts, id];
                        failed += 1;
                        continue;
                    }
                    if (error instanceof ApiError && error.status === 401) {
                        auth.markExpired();
                        this.addError = describeError(error);
                        return;
                    }
                    this.addError = describeError(error);
                    return;
                }
            }
            if (added > 0) void chat.loadModels();
            if (failed > 0) {
                this.addError = `${failed} model${failed === 1 ? "" : "s"} already exist and were skipped.`;
            } else if (added > 0) {
                this.closeDiscovery();
            }
        } catch (error) {
            this.addError = describeError(error);
        } finally {
            this.adding = false;
        }
    }
}

export const connections = new ConnectionsStore();
