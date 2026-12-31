<script lang="ts">
    import Icon from "../atoms/Icon.svelte";
    import type { ModelSummary } from "$lib/api/types";
    import {
        modelDisplayName,
        providerLabel,
        providerKeyFromId,
    } from "$lib/model-picker/group";

    let {
        model,
        selected = false,
        highlighted = false,
        showProvider = false,
        onselect,
        onhighlight,
    }: {
        model: ModelSummary;
        selected?: boolean;
        highlighted?: boolean;
        showProvider?: boolean;
        onselect?: (id: string) => void;
        onhighlight?: () => void;
    } = $props();

    const name = $derived(modelDisplayName(model));
    const provider = $derived(providerLabel(providerKeyFromId(model.id)));
</script>

<button
    type="button"
    class="dokk-model-picker__row"
    role="option"
    id={`dokk-model-picker-option-${model.id}`}
    aria-selected={selected ? "true" : "false"}
    data-highlighted={highlighted ? "true" : undefined}
    data-selected={selected ? "true" : undefined}
    onclick={() => onselect?.(model.id)}
    onmouseenter={() => onhighlight?.()}
>
    <span class="dokk-model-picker__row-label">
        <span class="dokk-model-picker__row-name">{name}</span>
        {#if showProvider}
            <span class="dokk-model-picker__row-provider">{provider}</span>
        {/if}
    </span>
    {#if selected}
        <Icon name="check" size="compact" />
    {/if}
</button>

<style>
    .dokk-model-picker__row {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: var(--dokk-spacing-sm);
        width: 100%;
        min-height: var(--dokk-spacing-xl);
        padding: 0 var(--dokk-spacing-sm);
        border: none;
        border-radius: var(--dokk-radius-md);
        background: transparent;
        color: var(--dokk-semantic-onSurface);
        font: var(--dokk-style-subhead);
        text-align: left;
        cursor: pointer;
    }

    .dokk-model-picker__row[data-highlighted="true"] {
        background: color-mix(
            in srgb,
            var(--dokk-semantic-onSurface) 6%,
            transparent
        );
    }

    .dokk-model-picker__row[data-selected="true"] {
        background: color-mix(
            in srgb,
            var(--dokk-semantic-onSurface) 12%,
            transparent
        );
    }

    .dokk-model-picker__row:focus-visible {
        outline: var(--dokk-borderWidth-focusRing) solid
            var(--dokk-semantic-focusRing);
        outline-offset: calc(var(--dokk-borderWidth-focusRing) * -1);
    }

    .dokk-model-picker__row-label {
        display: flex;
        align-items: baseline;
        gap: var(--dokk-spacing-sm);
        min-width: 0;
    }

    .dokk-model-picker__row-name {
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .dokk-model-picker__row-provider {
        flex-shrink: 0;
        color: var(--dokk-semantic-onSurfaceMuted);
        font: var(--dokk-style-caption);
    }
</style>
