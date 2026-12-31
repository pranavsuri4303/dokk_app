<script lang="ts">
    import Badge from "../atoms/Badge.svelte";
    import Button from "../atoms/Button.svelte";
    import Icon from "../atoms/Icon.svelte";
    import IconButton from "../atoms/IconButton.svelte";
    import type { ConnectionResponse } from "$lib/api/types";

    let {
        connection,
        discovering = false,
        confirming = false,
        deleting = false,
        onfetch,
        onedit,
        ondelete,
        oncanceldelete,
        onconfirmdelete,
    }: {
        connection: ConnectionResponse;
        discovering?: boolean;
        confirming?: boolean;
        deleting?: boolean;
        onfetch?: () => void;
        onedit?: () => void;
        ondelete?: () => void;
        oncanceldelete?: () => void;
        onconfirmdelete?: () => void;
    } = $props();

    function connectionLabel(item: ConnectionResponse): string {
        const name = item.config?.name;
        return typeof name === "string" && name.trim() ? name.trim() : item.url;
    }

    function kindTone(
        kind: ConnectionResponse["kind"],
    ): "default" | "info" | "warning" | "danger" {
        if (kind === "ollama") return "info";
        if (kind === "mcp") return "warning";
        if (kind === "acp") return "danger";
        return "default";
    }

    const label = $derived(connectionLabel(connection));
</script>

<li class="providers-row">
    <div class="providers-row__main">
        <div class="providers-row__heading">
            <span class="providers-row__name">{label}</span>
            <Badge variant={kindTone(connection.kind)}>{connection.kind}</Badge>
            {#if typeof connection.config?.prefix === "string" && connection.config.prefix}
                <span class="providers-row__prefix"
                    >{connection.config.prefix}:</span
                >
            {/if}
        </div>
        <span class="providers-row__url">{connection.url}</span>
        <span class="providers-row__key">
            {#if connection.has_key}
                <Icon name="lock" size="sm" tone="muted" />
                <span>{connection.key_hint ?? "Key stored"}</span>
            {:else}
                <Icon name="wifiOff" size="sm" tone="muted" />
                <span>No API key</span>
            {/if}
        </span>
    </div>
    <div class="providers-row__actions">
        <Button
            variant="ghost"
            size="xs"
            loading={discovering}
            onclick={onfetch}
        >
            Fetch models
        </Button>
        <IconButton
            icon="pencil"
            label="Edit {label}"
            variant="ghost"
            size="sm"
            onclick={onedit}
        />
        <IconButton
            icon="trash"
            label="Delete {label}"
            variant="ghost"
            size="sm"
            onclick={ondelete}
        />
    </div>
    {#if confirming}
        <div
            class="providers-row__confirm"
            role="alertdialog"
            aria-label="Delete this connection?"
        >
            <span>Delete this connection?</span>
            <Button variant="ghost" size="xs" onclick={oncanceldelete}
                >Cancel</Button
            >
            <Button
                variant="destructive"
                size="xs"
                loading={deleting}
                onclick={onconfirmdelete}
            >
                Delete
            </Button>
        </div>
    {/if}
</li>

<style>
    .providers-row {
        display: flex;
        flex-direction: column;
        gap: var(--dokk-spacing-sm);
        padding: var(--dokk-spacing-md);
        border-radius: var(--dokk-radius-xxl);
        border: var(--dokk-hairline-width) solid
            var(--dokk-comp-settings-card-border);
        background: var(--dokk-semantic-surface);
    }

    .providers-row__main {
        display: flex;
        flex-direction: column;
        gap: var(--dokk-spacing-xs);
        min-width: 0;
    }

    .providers-row__heading {
        display: flex;
        align-items: center;
        gap: var(--dokk-spacing-sm);
        min-width: 0;
    }

    .providers-row__name {
        font: var(--dokk-style-bodyStrong);
        color: var(--dokk-semantic-onSurface);
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .providers-row__prefix {
        font: var(--dokk-style-code);
        color: var(--dokk-semantic-onSurfaceMuted);
    }

    .providers-row__url {
        font: var(--dokk-style-small);
        color: var(--dokk-semantic-onSurfaceMuted);
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .providers-row__key {
        display: inline-flex;
        align-items: center;
        gap: var(--dokk-spacing-xs);
        font: var(--dokk-style-small);
        color: var(--dokk-semantic-onSurfaceSecondary);
    }

    .providers-row__actions {
        display: flex;
        align-items: center;
        gap: var(--dokk-spacing-xs);
    }

    .providers-row__confirm {
        display: flex;
        align-items: center;
        gap: var(--dokk-spacing-sm);
        padding: var(--dokk-spacing-sm) var(--dokk-spacing-md);
        border-radius: var(--dokk-radius-md);
        background: var(--dokk-semantic-surfaceContainerHigh);
        font: var(--dokk-style-body);
    }

    .providers-row__confirm span {
        flex: 1;
        min-width: 0;
    }
</style>
