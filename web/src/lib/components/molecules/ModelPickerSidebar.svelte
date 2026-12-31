<script lang="ts">
    import type { ModelPickerProvider } from "$lib/model-picker/group";
    import { providerInitial } from "$lib/model-picker/group";

    let {
        providers = [],
        selectedKey = "",
        onselect,
        onfocussearch,
    }: {
        providers?: ModelPickerProvider[];
        selectedKey?: string;
        onselect?: (key: string) => void;
        onfocussearch?: () => void;
    } = $props();

    function handleKeydown(event: KeyboardEvent) {
        if (event.altKey || event.ctrlKey || event.metaKey) return;
        if (event.key === "ArrowRight") {
            event.preventDefault();
            onfocussearch?.();
            return;
        }
        if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return;
        event.preventDefault();
        const index = providers.findIndex(
            (provider) => provider.key === selectedKey,
        );
        const delta = event.key === "ArrowDown" ? 1 : -1;
        const next =
            providers[(index + delta + providers.length) % providers.length] ??
            providers[0];
        if (next) onselect?.(next.key);
    }
</script>

<div
    class="dokk-model-picker__rail"
    role="toolbar"
    aria-label="Providers"
    aria-orientation="vertical"
    data-model-picker-sidebar="true"
    tabindex="-1"
    onkeydown={handleKeydown}
>
    {#each providers as provider (provider.key)}
        <button
            type="button"
            class="dokk-model-picker__rail-btn"
            aria-pressed={provider.key === selectedKey ? "true" : "false"}
            aria-label={provider.label}
            title={provider.label}
            onclick={() => onselect?.(provider.key)}
        >
            {providerInitial(provider.key)}
        </button>
    {/each}
</div>

<style>
    .dokk-model-picker__rail {
        display: flex;
        flex-direction: column;
        flex-shrink: 0;
        gap: var(--dokk-spacing-xs);
        width: var(--dokk-spacing-nav);
        padding: var(--dokk-spacing-xs);
        overflow-y: auto;
        background: var(--dokk-semantic-surfaceContainerLow);
        border-right: var(--dokk-borderWidth-hairline) solid
            var(--dokk-semantic-surfaceContainerHigh);
    }

    .dokk-model-picker__rail-btn {
        display: flex;
        align-items: center;
        justify-content: center;
        width: 100%;
        aspect-ratio: 1;
        border: none;
        border-radius: var(--dokk-radius-md);
        background: transparent;
        color: var(--dokk-semantic-onSurfaceSecondary);
        font: var(--dokk-style-subhead);
        cursor: pointer;
    }

    .dokk-model-picker__rail-btn:hover,
    .dokk-model-picker__rail-btn:focus-visible {
        background: color-mix(
            in srgb,
            var(--dokk-semantic-onSurface) 6%,
            transparent
        );
        color: var(--dokk-semantic-onSurface);
    }

    .dokk-model-picker__rail-btn[aria-pressed="true"] {
        background: color-mix(
            in srgb,
            var(--dokk-semantic-onSurface) 12%,
            transparent
        );
        color: var(--dokk-semantic-onSurface);
    }

    .dokk-model-picker__rail-btn:focus-visible {
        outline: var(--dokk-borderWidth-focusRing) solid
            var(--dokk-semantic-focusRing);
        outline-offset: calc(var(--dokk-borderWidth-focusRing) * -1);
    }
</style>
