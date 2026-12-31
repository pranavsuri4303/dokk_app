<script lang="ts">
    import Button from "../atoms/Button.svelte";
    import Icon from "../atoms/Icon.svelte";
    import IconButton from "../atoms/IconButton.svelte";
    import Input from "../atoms/Input.svelte";
    import Spinner from "../atoms/Spinner.svelte";
    import EmptyState from "../molecules/EmptyState.svelte";
    import type { ConnectionResponse, DiscoveredModel } from "$lib/api/types";

    let {
        connection,
        models = [],
        discoveryState = "loading",
        discoveryError = null,
        truncated = false,
        selected = [],
        discoveryPrefix = $bindable(""),
        addError = null,
        adding = false,
        modelIdFor,
        onback,
        onretry,
        ontoggle,
        onselectall,
        onclear,
        onadd,
    }: {
        connection: ConnectionResponse;
        models?: DiscoveredModel[];
        discoveryState?: "loading" | "ready" | "error";
        discoveryError?: string | null;
        truncated?: boolean;
        selected?: string[];
        discoveryPrefix?: string;
        addError?: string | null;
        adding?: boolean;
        modelIdFor?: (discoveredId: string) => string;
        onback?: () => void;
        onretry?: () => void;
        ontoggle?: (id: string) => void;
        onselectall?: () => void;
        onclear?: () => void;
        onadd?: () => void;
    } = $props();

    const isOllama = $derived(connection.kind === "ollama");
</script>

<div class="providers-models">
    <div class="providers-models__header">
        <IconButton
            icon="arrowLeft"
            label="Back to providers"
            variant="ghost"
            size="sm"
            onclick={onback}
        />
        <div class="providers-models__heading">
            <strong class="providers-models__title">Add models</strong>
            <span class="providers-models__subtitle">{connection.url}</span>
        </div>
    </div>

    {#if !isOllama}
        <div class="providers-models__prefix">
            <Input
                bind:value={discoveryPrefix}
                label="Model prefix"
                placeholder="openai"
                ariaLabel="Model prefix"
            />
            <p class="providers-models__hint">
                Models are registered as
                <code class="providers-models__code"
                    >{discoveryPrefix || "openai"}:&lt;id&gt;</code
                >.
            </p>
        </div>
    {/if}

    {#if discoveryState === "loading"}
        <div class="providers-models__state" role="status">
            <Spinner size="sm" />
            <span>Fetching models…</span>
        </div>
    {:else if discoveryState === "error"}
        <div class="providers-models__state" role="alert">
            <Icon name="alert" size="md" tone="danger" />
            <p class="providers-models__error">
                {discoveryError ?? "Could not fetch models."}
            </p>
            <Button variant="secondary" onclick={onretry}>Retry</Button>
        </div>
    {:else if models.length === 0}
        <EmptyState
            icon="database"
            title="No models found"
            description="This endpoint returned no models."
        />
    {:else}
        <div class="providers-models__toolbar">
            <span class="providers-models__count">
                {selected.length} of {models.length} selected
            </span>
            <div class="providers-models__toolbar-actions">
                <Button variant="ghost" size="xs" onclick={onselectall}
                    >Select all</Button
                >
                <Button variant="ghost" size="xs" onclick={onclear}
                    >Clear</Button
                >
            </div>
        </div>
        {#if truncated}
            <p class="providers-models__hint">
                Showing a capped subset of the endpoint's models.
            </p>
        {/if}
        <ul class="providers-models__list" aria-label="Discovered models">
            {#each models as model (model.id)}
                <li class="providers-models__row">
                    <label class="providers-models__label">
                        <input
                            type="checkbox"
                            class="providers-models__checkbox"
                            checked={selected.includes(model.id)}
                            onchange={() => ontoggle?.(model.id)}
                        />
                        <span class="providers-models__names">
                            <span class="providers-models__name">
                                {model.name?.trim() ? model.name : model.id}
                            </span>
                            <code class="providers-models__id">
                                {modelIdFor?.(model.id) ?? model.id}
                            </code>
                        </span>
                    </label>
                </li>
            {/each}
        </ul>
    {/if}

    {#if addError}
        <div class="providers-models__error" role="alert">{addError}</div>
    {/if}

    {#if discoveryState === "ready" && models.length > 0}
        <div class="providers-models__actions">
            <Button
                variant="primary"
                disabled={selected.length === 0}
                loading={adding}
                onclick={onadd}
            >
                {selected.length > 0
                    ? `Add ${selected.length} selected model${selected.length === 1 ? "" : "s"}`
                    : "Add selected models"}
            </Button>
        </div>
    {/if}
</div>

<style>
    .providers-models {
        display: flex;
        flex-direction: column;
        gap: var(--dokk-spacing-md);
    }

    .providers-models__header {
        display: flex;
        align-items: center;
        gap: var(--dokk-spacing-sm);
    }

    .providers-models__heading {
        display: flex;
        flex-direction: column;
        min-width: 0;
    }

    .providers-models__title {
        font: var(--dokk-style-bodyStrong);
        color: var(--dokk-semantic-onSurface);
    }

    .providers-models__subtitle {
        font: var(--dokk-style-small);
        color: var(--dokk-semantic-onSurfaceMuted);
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .providers-models__prefix {
        display: flex;
        flex-direction: column;
        gap: var(--dokk-spacing-xs);
    }

    .providers-models__hint {
        margin: 0;
        font: var(--dokk-style-small);
        color: var(--dokk-semantic-onSurfaceMuted);
    }

    .providers-models__code {
        font: var(--dokk-style-code);
        color: var(--dokk-semantic-onSurfaceSecondary);
    }

    .providers-models__state {
        display: flex;
        align-items: center;
        justify-content: center;
        gap: var(--dokk-spacing-sm);
        padding: var(--dokk-spacing-xl) var(--dokk-spacing-md);
        color: var(--dokk-semantic-onSurfaceSecondary);
        font: var(--dokk-style-body);
    }

    .providers-models__state:has(.providers-models__error) {
        flex-direction: column;
    }

    .providers-models__error {
        margin: 0;
        color: var(--dokk-semantic-onSurface);
        font: var(--dokk-style-body);
        text-align: center;
    }

    .providers-models__toolbar {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: var(--dokk-spacing-sm);
    }

    .providers-models__count {
        font: var(--dokk-style-small);
        color: var(--dokk-semantic-onSurfaceMuted);
    }

    .providers-models__toolbar-actions {
        display: flex;
        gap: var(--dokk-spacing-xs);
    }

    .providers-models__list {
        list-style: none;
        margin: 0;
        padding: 0;
        display: flex;
        flex-direction: column;
        gap: var(--dokk-spacing-xxxs);
        max-height: var(--dokk-component-modelPicker-max-height);
        overflow-y: auto;
    }

    .providers-models__row {
        margin: 0;
    }

    .providers-models__label {
        display: flex;
        align-items: center;
        gap: var(--dokk-spacing-sm);
        min-height: var(--dokk-component-menu-item-height);
        padding: var(--dokk-spacing-sm) var(--dokk-spacing-md);
        border-radius: var(--dokk-radius-lg);
        cursor: pointer;
    }

    .providers-models__label:hover {
        background: var(--dokk-semantic-surfaceContainerHigh);
    }

    .providers-models__checkbox {
        width: var(--dokk-iconSize-md);
        height: var(--dokk-iconSize-md);
        flex-shrink: 0;
        accent-color: var(--dokk-semantic-accent);
        cursor: pointer;
    }

    .providers-models__names {
        display: flex;
        flex-direction: column;
        min-width: 0;
    }

    .providers-models__name {
        color: var(--dokk-semantic-onSurface);
        font: var(--dokk-style-body);
    }

    .providers-models__id {
        font: var(--dokk-style-code);
        color: var(--dokk-semantic-onSurfaceMuted);
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .providers-models__actions {
        display: flex;
        justify-content: flex-end;
    }
</style>
