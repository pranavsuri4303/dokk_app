<script lang="ts">
    import Icon from "../atoms/Icon.svelte";

    let {
        tab = "files",
        ontabchange,
    }: {
        tab?: "files" | "changes";
        ontabchange?: (tab: "files" | "changes") => void;
    } = $props();
</script>

<div class="dokk-files-tabs" role="group" aria-label="Inspector tabs">
    <button
        class="dokk-files-tabs__tab"
        type="button"
        aria-pressed={tab === "files"}
        onclick={() => ontabchange?.("files")}
    >
        <Icon name="fileText" size="sm" />
        Files
    </button>
    <button
        class="dokk-files-tabs__tab"
        type="button"
        aria-pressed={tab === "changes"}
        onclick={() => ontabchange?.("changes")}
    >
        <Icon name="code" size="sm" />
        Changes
    </button>
</div>

<style>
    .dokk-files-tabs {
        display: flex;
        align-items: center;
        gap: var(--dokk-spacing-xs);
        padding: var(--dokk-spacing-xs) var(--dokk-spacing-md);
        border-bottom: var(--dokk-hairline-width) solid
            var(--dokk-semantic-surfaceContainerHigh);
    }

    .dokk-files-tabs__tab {
        display: inline-flex;
        align-items: center;
        gap: var(--dokk-spacing-xs);
        height: var(--dokk-controlSize-sm-height);
        padding: 0 var(--dokk-controlSize-sm-padding-x);
        border: none;
        border-radius: var(--dokk-radius-md);
        background: transparent;
        color: var(--dokk-semantic-onSurfaceSecondary);
        font: var(--dokk-style-small);
        cursor: pointer;
    }

    .dokk-files-tabs__tab:hover {
        background: var(--dokk-comp-button-ghost-hover-bg);
        color: var(--dokk-semantic-onSurface);
    }

    .dokk-files-tabs__tab[aria-pressed="true"] {
        background: var(--dokk-comp-sidebar-item-active-bg);
        color: var(--dokk-semantic-onSurface);
        font-weight: var(--dokk-font-weight-semibold);
    }

    .dokk-files-tabs__tab:focus-visible {
        outline: var(--dokk-borderWidth-focusRing) solid
            var(--dokk-semantic-focusRing);
        outline-offset: calc(var(--dokk-borderWidth-focusRing) * -1);
    }

    .dokk-files-tabs__tab :global(.dokk-icon) {
        color: var(--dokk-semantic-onSurfaceMuted);
    }

    .dokk-files-tabs__tab[aria-pressed="true"] :global(.dokk-icon) {
        color: var(--dokk-semantic-onSurface);
    }
</style>
