<script lang="ts">
    import Icon from "../atoms/Icon.svelte";
    import Spinner from "../atoms/Spinner.svelte";
    import Select from "../molecules/Select.svelte";
    import type { WorkspaceView } from "$lib/api/types";

    let {
        workspaces = [],
        selectedId = "",
        workspacesLoading = false,
        workspacesError = null,
        searchQuery = "",
        showHidden = false,
        respectIgnore = false,
        onselectworkspace,
        onretryworkspaces,
        onsearch,
        onhiddenchange,
        onignorechange,
    }: {
        workspaces?: WorkspaceView[];
        selectedId?: string;
        workspacesLoading?: boolean;
        workspacesError?: string | null;
        searchQuery?: string;
        showHidden?: boolean;
        respectIgnore?: boolean;
        onselectworkspace?: (id: string) => void;
        onretryworkspaces?: () => void;
        onsearch?: (query: string) => void;
        onhiddenchange?: (value: boolean) => void;
        onignorechange?: (value: boolean) => void;
    } = $props();

    const workspaceOptions = $derived(
        workspaces.map((workspace) => ({
            value: workspace.id,
            label: workspace.title,
        })),
    );

    function handleSearchInput(event: Event) {
        const target = event.currentTarget as HTMLInputElement | null;
        onsearch?.(target?.value ?? searchQuery);
    }
</script>

<div class="dokk-files-toolbar__workspace">
    {#if workspacesLoading && workspaces.length === 0}
        <Spinner size="sm" />
        <span class="sr-only">Loading workspaces</span>
    {:else if workspacesError}
        <span class="dokk-files-toolbar__error" role="alert"
            >{workspacesError}</span
        >
        {#if onretryworkspaces}
            <button
                class="dokk-files-toolbar__retry"
                type="button"
                onclick={onretryworkspaces}
            >
                Retry
            </button>
        {/if}
    {:else if workspaces.length === 0}
        <span class="dokk-files-toolbar__empty">No workspaces available.</span>
    {:else if workspaces.length === 1}
        <span class="dokk-files-toolbar__single" title={workspaces[0].path}
            >{workspaces[0].title}</span
        >
    {:else}
        <Select
            value={selectedId}
            options={workspaceOptions}
            placeholder="Workspace"
            ariaLabel="Workspace"
            onchange={(id) => onselectworkspace?.(id)}
        />
    {/if}
</div>

<div class="dokk-files-toolbar">
    <div class="dokk-files-toolbar__search">
        <Icon name="search" size="sm" />
        <input
            class="dokk-files-toolbar__search-input"
            type="search"
            placeholder="Search files"
            aria-label="Search files"
            value={searchQuery}
            oninput={handleSearchInput}
        />
    </div>
    <label class="dokk-files-toolbar__toggle">
        <input
            type="checkbox"
            checked={showHidden}
            onchange={() => onhiddenchange?.(!showHidden)}
        />
        <span>Hidden</span>
    </label>
    <label class="dokk-files-toolbar__toggle">
        <input
            type="checkbox"
            checked={respectIgnore}
            onchange={() => onignorechange?.(!respectIgnore)}
        />
        <span>Ignore</span>
    </label>
</div>

<style>
    .dokk-files-toolbar__workspace {
        display: flex;
        align-items: center;
        gap: var(--dokk-spacing-sm);
        min-height: var(--dokk-controlSize-sm-height);
        padding: var(--dokk-spacing-xs) var(--dokk-spacing-md);
        border-bottom: var(--dokk-hairline-width) solid
            var(--dokk-semantic-surfaceContainerHigh);
    }

    .dokk-files-toolbar__workspace :global(.dokk-select__trigger) {
        min-width: 0;
        width: 100%;
    }

    .dokk-files-toolbar__single {
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
        font: var(--dokk-style-small);
        color: var(--dokk-semantic-onSurfaceSecondary);
    }

    .dokk-files-toolbar__empty,
    .dokk-files-toolbar__error {
        font: var(--dokk-style-small);
        color: var(--dokk-semantic-onSurfaceMuted);
    }

    .dokk-files-toolbar__error {
        color: var(--dokk-color-danger-400);
    }

    .dokk-files-toolbar__retry {
        padding: var(--dokk-spacing-xs) var(--dokk-spacing-sm);
        border: none;
        border-radius: var(--dokk-radius-md);
        background: var(--dokk-comp-button-ghost-bg);
        color: var(--dokk-semantic-onSurface);
        font: var(--dokk-style-small);
        cursor: pointer;
    }

    .dokk-files-toolbar {
        display: flex;
        align-items: center;
        gap: var(--dokk-spacing-sm);
        padding: var(--dokk-spacing-xs) var(--dokk-spacing-md);
        border-bottom: var(--dokk-hairline-width) solid
            var(--dokk-semantic-surfaceContainerHigh);
    }

    .dokk-files-toolbar__search {
        position: relative;
        display: flex;
        align-items: center;
        flex: 1;
        min-width: 0;
    }

    .dokk-files-toolbar__search :global(.dokk-icon) {
        position: absolute;
        left: var(--dokk-spacing-sm);
        color: var(--dokk-comp-input-placeholder-fg);
        pointer-events: none;
    }

    .dokk-files-toolbar__search-input {
        width: 100%;
        height: var(--dokk-component-input-height);
        padding: 0 var(--dokk-component-input-padding-x) 0
            calc(
                var(--dokk-component-input-padding-x) +
                    var(--dokk-iconSize-sm) + var(--dokk-spacing-tight)
            );
        border-radius: var(--dokk-radius-lg);
        border: var(--dokk-hairline-width) solid var(--dokk-comp-input-border);
        background: var(--dokk-comp-input-bg);
        color: var(--dokk-comp-input-fg);
        font: var(--dokk-style-body);
        outline: none;
    }

    .dokk-files-toolbar__search-input:focus {
        border-color: var(--dokk-comp-input-focus-border);
    }

    .dokk-files-toolbar__search-input:focus-visible {
        outline: var(--dokk-borderWidth-focusRing) solid
            var(--dokk-semantic-focusRing);
        outline-offset: calc(var(--dokk-borderWidth-focusRing) * -1);
    }

    .dokk-files-toolbar__retry:focus-visible {
        outline: var(--dokk-borderWidth-focusRing) solid
            var(--dokk-semantic-focusRing);
        outline-offset: calc(var(--dokk-borderWidth-focusRing) * -1);
    }

    .dokk-files-toolbar__search-input::placeholder {
        color: var(--dokk-comp-input-placeholder-fg);
    }

    .dokk-files-toolbar__toggle {
        display: inline-flex;
        align-items: center;
        gap: var(--dokk-spacing-xs);
        font: var(--dokk-style-small);
        color: var(--dokk-semantic-onSurfaceSecondary);
        cursor: pointer;
        white-space: nowrap;
    }

    .dokk-files-toolbar__toggle input {
        accent-color: var(--dokk-semantic-accent);
        margin: 0;
    }
</style>
