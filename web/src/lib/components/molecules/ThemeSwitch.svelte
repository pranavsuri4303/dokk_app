<script lang="ts">
    import { DARK_THEMES, theme } from "$lib/stores/theme.svelte";
</script>

<div class="dokk-theme-switch" role="radiogroup" aria-label="Dark theme">
    {#each DARK_THEMES as item (item.id)}
        <button
            type="button"
            class="dokk-theme-switch__option"
            role="radio"
            aria-checked={theme.id === item.id}
            data-active={theme.id === item.id}
            onclick={() => theme.apply(item.id)}
        >
            {item.label}
        </button>
    {/each}
</div>

<style>
    .dokk-theme-switch {
        display: inline-flex;
        flex-wrap: wrap;
        gap: var(--dokk-spacing-xs);
        padding: var(--dokk-spacing-xs);
        border-radius: var(--dokk-radius-md);
        background: var(--dokk-semantic-surfaceContainerLow);
        border: var(--dokk-hairline-width) solid
            var(--dokk-semantic-surfaceContainerHigh);
    }

    .dokk-theme-switch__option {
        height: var(--dokk-controlSize-sm-height);
        padding: 0 var(--dokk-controlSize-sm-padding-x);
        border: none;
        border-radius: var(--dokk-radius-sm);
        background: transparent;
        color: var(--dokk-semantic-onSurfaceSecondary);
        font: var(--dokk-style-caption);
        cursor: pointer;
    }

    .dokk-theme-switch__option:focus-visible {
        outline: var(--dokk-borderWidth-focusRing) solid
            var(--dokk-semantic-focusRing);
        outline-offset: var(--dokk-borderWidth-focusRing);
    }

    .dokk-theme-switch__option:disabled {
        opacity: var(--dokk-opacity-disabled);
        cursor: not-allowed;
    }

    .dokk-theme-switch__option:hover {
        background: var(--dokk-semantic-surfaceContainerHigh);
        color: var(--dokk-semantic-onSurface);
    }

    .dokk-theme-switch__option[data-active="true"] {
        background: var(--dokk-semantic-surfaceRaised);
        color: var(--dokk-semantic-onSurface);
        font-weight: var(--dokk-font-weight-semibold);
    }
</style>
