<script lang="ts">
    import Icon from "../atoms/Icon.svelte";
    import Skeleton from "../atoms/Skeleton.svelte";
    import type { WorkspaceFileSearchMatch } from "$lib/api/types";

    let {
        matches = [],
        loading = false,
        error = null,
        truncated = false,
        onopen,
    }: {
        matches?: WorkspaceFileSearchMatch[];
        loading?: boolean;
        error?: string | null;
        truncated?: boolean;
        onopen?: (match: WorkspaceFileSearchMatch) => void;
    } = $props();

    const skeletonRows = [0, 1, 2, 3, 4];
</script>

<div class="dokk-files-results" aria-label="Search results">
    {#if loading}
        <div
            class="dokk-files-results__skeleton"
            role="status"
            aria-label="Searching files"
        >
            {#each skeletonRows as row (row)}
                <Skeleton
                    width={row % 2 === 0 ? "90%" : "72%"}
                    height="var(--dokk-iconSize-lg)"
                />
            {/each}
        </div>
    {:else if error}
        <div class="dokk-files-results__state" role="alert">{error}</div>
    {:else if matches.length === 0}
        <div class="dokk-files-results__state">No matches.</div>
    {:else}
        <ul class="dokk-files-results__list">
            {#each matches as match (match.path)}
                <li>
                    <button
                        class="dokk-files-results__result"
                        type="button"
                        onclick={() => onopen?.(match)}
                    >
                        <Icon
                            name={match.kind === "directory"
                                ? "folder"
                                : "fileText"}
                            size="sm"
                        />
                        <span class="dokk-files-results__name"
                            >{match.name}</span
                        >
                        <span class="dokk-files-results__path"
                            >{match.path}</span
                        >
                    </button>
                </li>
            {/each}
        </ul>
        {#if truncated}
            <div class="dokk-files-results__state">Results truncated.</div>
        {/if}
    {/if}
</div>

<style>
    .dokk-files-results {
        flex: 1;
        min-height: 0;
        overflow-y: auto;
    }

    .dokk-files-results__list {
        list-style: none;
        margin: 0;
        padding: var(--dokk-spacing-xs);
    }

    .dokk-files-results__result {
        display: flex;
        align-items: center;
        gap: var(--dokk-spacing-sm);
        width: 100%;
        padding: var(--dokk-spacing-xs) var(--dokk-spacing-sm);
        border: none;
        border-radius: var(--dokk-radius-lg);
        background: transparent;
        color: var(--dokk-semantic-onSurfaceSecondary);
        font: var(--dokk-style-subhead);
        text-align: left;
        cursor: pointer;
    }

    .dokk-files-results__result:hover {
        background: var(--dokk-comp-sidebar-item-hover-bg);
        color: var(--dokk-semantic-onSurface);
    }

    .dokk-files-results__result:focus-visible {
        outline: var(--dokk-borderWidth-focusRing) solid
            var(--dokk-semantic-focusRing);
        outline-offset: calc(var(--dokk-borderWidth-focusRing) * -1);
    }

    .dokk-files-results__result :global(.dokk-icon) {
        flex-shrink: 0;
        color: var(--dokk-semantic-onSurfaceMuted);
    }

    .dokk-files-results__name {
        flex-shrink: 0;
    }

    .dokk-files-results__path {
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
        color: var(--dokk-semantic-onSurfaceMuted);
    }

    .dokk-files-results__skeleton {
        display: flex;
        flex-direction: column;
        gap: var(--dokk-spacing-xs);
        padding: var(--dokk-spacing-sm);
    }

    .dokk-files-results__state {
        display: flex;
        align-items: center;
        justify-content: center;
        gap: var(--dokk-spacing-sm);
        padding: var(--dokk-spacing-lg);
        color: var(--dokk-semantic-onSurfaceMuted);
        font: var(--dokk-style-small);
        text-align: center;
    }
</style>
