<script lang="ts">
    import Button from "../atoms/Button.svelte";
    import Icon from "../atoms/Icon.svelte";
    import Skeleton from "../atoms/Skeleton.svelte";
    import EmptyState from "../molecules/EmptyState.svelte";
    import ConnectionForm from "./ConnectionForm.svelte";
    import ModelPickerList from "./ModelPickerList.svelte";
    import ProviderConnectionRow from "./ProviderConnectionRow.svelte";
    import type { ConnectionResponse, DiscoveredModel } from "$lib/api/types";

    let {
        embedded = false,
        connections = [],
        state = "idle",
        error = null,
        formOpen = false,
        editing = false,
        presetId = "openai",
        label = $bindable(""),
        url = $bindable(""),
        apiKey = $bindable(""),
        prefix = $bindable(""),
        formError = null,
        saving = false,
        editingHasKey = false,
        discoveryConnection = undefined,
        discoveryModels = [],
        discoveryState = "loading",
        discoveryError = null,
        discoveryTruncated = false,
        selected = [],
        discoveryPrefix = $bindable(""),
        addError = null,
        adding = false,
        discoveringId = null,
        deletingId = null,
        confirmingId = $bindable<string | null>(null),
        modelIdFor,
        onretry,
        onfetch,
        onedit,
        onrequestdelete,
        onconfirmdelete,
        oncreate,
        onpresetchange,
        onclearkey,
        oncancelform,
        onsaveform,
        onclosediscovery,
        onretrydiscovery,
        ontogglemodel,
        onselectall,
        onclearselection,
        onaddmodels,
    }: {
        embedded?: boolean;
        connections?: ConnectionResponse[];
        state?: "idle" | "loading" | "error";
        error?: string | null;
        formOpen?: boolean;
        editing?: boolean;
        presetId?: string;
        label?: string;
        url?: string;
        apiKey?: string;
        prefix?: string;
        formError?: string | null;
        saving?: boolean;
        editingHasKey?: boolean;
        discoveryConnection?: ConnectionResponse;
        discoveryModels?: DiscoveredModel[];
        discoveryState?: "loading" | "ready" | "error";
        discoveryError?: string | null;
        discoveryTruncated?: boolean;
        selected?: string[];
        discoveryPrefix?: string;
        addError?: string | null;
        adding?: boolean;
        discoveringId?: string | null;
        deletingId?: string | null;
        confirmingId?: string | null;
        modelIdFor?: (discoveredId: string) => string;
        onretry?: () => void;
        onfetch?: (connection: ConnectionResponse) => void;
        onedit?: (connection: ConnectionResponse) => void;
        onrequestdelete?: (id: string) => void;
        onconfirmdelete?: (connection: ConnectionResponse) => void;
        oncreate?: () => void;
        onpresetchange?: (id: string) => void;
        onclearkey?: () => void;
        oncancelform?: () => void;
        onsaveform?: () => void;
        onclosediscovery?: () => void;
        onretrydiscovery?: () => void;
        ontogglemodel?: (id: string) => void;
        onselectall?: () => void;
        onclearselection?: () => void;
        onaddmodels?: () => void;
    } = $props();

    const skeletonRows = [0, 1, 2];
</script>

<div class="providers" data-embedded={embedded}>
    <div class="providers__body">
        {#if formOpen}
            <ConnectionForm
                {editing}
                {presetId}
                bind:label
                bind:url
                bind:apiKey
                bind:prefix
                {formError}
                {saving}
                hasKey={editingHasKey}
                {onpresetchange}
                onclearKey={onclearkey}
                oncancel={oncancelform}
                onsave={onsaveform}
            />
        {:else if discoveryConnection}
            <ModelPickerList
                connection={discoveryConnection}
                models={discoveryModels}
                {discoveryState}
                {discoveryError}
                truncated={discoveryTruncated}
                {selected}
                bind:discoveryPrefix
                {addError}
                {adding}
                {modelIdFor}
                onback={onclosediscovery}
                onretry={onretrydiscovery}
                ontoggle={ontogglemodel}
                {onselectall}
                onclear={onclearselection}
                onadd={onaddmodels}
            />
        {:else}
            <div class="providers__list">
                {#if state === "loading" && connections.length === 0}
                    <div
                        class="providers__skeleton"
                        role="status"
                        aria-label="Loading providers"
                    >
                        {#each skeletonRows as row (row)}
                            <Skeleton
                                width="100%"
                                height="calc(var(--dokk-controlSize-md-height) * 2)"
                            />
                        {/each}
                    </div>
                {:else if state === "error" && connections.length === 0}
                    <div class="providers__state" role="alert">
                        <Icon name="alert" size="md" tone="danger" />
                        <p class="providers__error">
                            {error ?? "Could not load providers."}
                        </p>
                        <Button variant="secondary" onclick={onretry}
                            >Retry</Button
                        >
                    </div>
                {:else if connections.length === 0}
                    <EmptyState
                        icon="wifi"
                        title="No providers yet"
                        description="Add an OpenAI-compatible provider or a local Ollama server, then fetch and add its models."
                    />
                {:else}
                    <ul
                        class="providers__items"
                        aria-label="Provider connections"
                    >
                        {#each connections as connection (connection.id)}
                            <ProviderConnectionRow
                                {connection}
                                discovering={discoveringId === connection.id}
                                confirming={confirmingId === connection.id}
                                deleting={deletingId === connection.id}
                                onfetch={() => onfetch?.(connection)}
                                onedit={() => onedit?.(connection)}
                                ondelete={() =>
                                    onrequestdelete?.(connection.id)}
                                oncanceldelete={() => (confirmingId = null)}
                                onconfirmdelete={() => {
                                    confirmingId = null;
                                    onconfirmdelete?.(connection);
                                }}
                            />
                        {/each}
                    </ul>
                {/if}

                {#if error && connections.length > 0}
                    <div class="providers__error-banner" role="alert">
                        {error}
                    </div>
                {/if}

                <div class="providers__add">
                    <Button variant="secondary" onclick={oncreate}>
                        <Icon name="plus" size="sm" />
                        Add connection
                    </Button>
                </div>

                <p class="providers__note">
                    <Icon name="lock" size="sm" tone="muted" />
                    <span>
                        API keys are stored encrypted per user and never shown
                        again. Only a masked hint is displayed.
                    </span>
                </p>
            </div>
        {/if}
    </div>
</div>

<style>
    .providers__body {
        min-width: 0;
    }

    .providers:not([data-embedded="true"]) .providers__body {
        overflow-y: auto;
        padding: 0 var(--dokk-spacing-lg) var(--dokk-spacing-lg);
    }

    .providers[data-embedded="true"] .providers__body {
        padding: 0;
    }

    .providers__list {
        display: flex;
        flex-direction: column;
        gap: var(--dokk-spacing-md);
    }

    .providers__skeleton {
        display: flex;
        flex-direction: column;
        gap: var(--dokk-spacing-sm);
    }

    .providers__state {
        display: flex;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        gap: var(--dokk-spacing-sm);
        padding: var(--dokk-spacing-xl) var(--dokk-spacing-md);
        color: var(--dokk-semantic-onSurfaceSecondary);
        font: var(--dokk-style-body);
    }

    .providers__error {
        margin: 0;
        color: var(--dokk-semantic-onSurface);
        text-align: center;
    }

    .providers__items {
        list-style: none;
        margin: 0;
        padding: 0;
        display: flex;
        flex-direction: column;
        gap: var(--dokk-spacing-sm);
    }

    .providers__error-banner {
        padding: var(--dokk-spacing-sm) var(--dokk-spacing-md);
        border-radius: var(--dokk-radius-md);
        border-left: var(--dokk-borderWidth-thick) solid
            var(--dokk-color-danger-400);
        background: var(--dokk-semantic-surfaceContainerHigh);
        color: var(--dokk-semantic-onSurface);
        font: var(--dokk-style-body);
    }

    .providers__add {
        display: flex;
        justify-content: flex-start;
    }

    .providers__note {
        display: flex;
        align-items: flex-start;
        gap: var(--dokk-spacing-sm);
        margin: 0;
        padding-top: var(--dokk-spacing-sm);
        border-top: var(--dokk-hairline-width) solid
            var(--dokk-semantic-surfaceContainerHigh);
        color: var(--dokk-semantic-onSurfaceMuted);
        font: var(--dokk-style-small);
    }
</style>
