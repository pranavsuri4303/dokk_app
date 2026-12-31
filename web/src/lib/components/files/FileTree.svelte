<script module lang="ts">
    import type { WorkspaceFileEntry } from "$lib/api/types";

    export type FileTreeDir = {
        entries: WorkspaceFileEntry[];
        expanded: boolean;
    };
</script>

<script lang="ts">
    import Icon from "../atoms/Icon.svelte";
    import Skeleton from "../atoms/Skeleton.svelte";

    interface Row {
        entry: WorkspaceFileEntry;
        depth: number;
    }

    let {
        dirs = {},
        currentPath = null,
        loading = false,
        error = null,
        onopenfile,
        ontoggledir,
        onretry,
    }: {
        dirs?: Record<string, FileTreeDir>;
        currentPath?: string | null;
        loading?: boolean;
        error?: string | null;
        onopenfile?: (path: string) => void;
        ontoggledir?: (path: string) => void;
        onretry?: () => void;
    } = $props();

    const rows = $derived.by<Row[]>(() => {
        const out: Row[] = [];
        const walk = (path: string, depth: number) => {
            const state = dirs[path];
            if (!state) return;
            for (const entry of state.entries) {
                out.push({ entry, depth });
                if (entry.kind === "directory" && dirs[entry.path]?.expanded) {
                    walk(entry.path, depth + 1);
                }
            }
        };
        walk("", 0);
        return out;
    });

    const skeletonRows = [0, 1, 2, 3, 4, 5, 6, 7];

    function isExpanded(path: string): boolean {
        return dirs[path]?.expanded ?? false;
    }

    function handleClick(entry: WorkspaceFileEntry): void {
        if (entry.kind === "directory") {
            ontoggledir?.(entry.path);
        } else {
            onopenfile?.(entry.path);
        }
    }

    function focusRow(index: number): void {
        const el = document.getElementById(`dokk-tree-row-${index}`);
        el?.focus();
    }

    function handleKeydown(event: KeyboardEvent, index: number): void {
        if (event.key === "ArrowDown") {
            event.preventDefault();
            focusRow(index + 1);
        } else if (event.key === "ArrowUp") {
            event.preventDefault();
            focusRow(index - 1);
        } else if (event.key === "Home") {
            event.preventDefault();
            focusRow(0);
        } else if (event.key === "End") {
            event.preventDefault();
            focusRow(rows.length - 1);
        }
    }
</script>

{#if loading}
    <div
        class="dokk-file-tree__skeleton"
        role="status"
        aria-label="Loading files"
    >
        {#each skeletonRows as row (row)}
            <Skeleton
                width={row % 3 === 0 ? "86%" : row % 3 === 1 ? "72%" : "64%"}
                height="var(--dokk-iconSize-lg)"
            />
        {/each}
    </div>
{:else if error}
    <div class="dokk-file-tree__state" role="alert">
        <Icon name="alertTriangle" size="sm" />
        <span>{error}</span>
        {#if onretry}
            <button
                class="dokk-file-tree__retry"
                type="button"
                onclick={onretry}>Retry</button
            >
        {/if}
    </div>
{:else if rows.length === 0}
    <div class="dokk-file-tree__state">This workspace has no files.</div>
{:else}
    <ul class="dokk-file-tree" role="tree" aria-label="Workspace files">
        {#each rows as row, index (row.entry.path)}
            <li role="none">
                <button
                    id={`dokk-tree-row-${index}`}
                    class="dokk-file-tree__row"
                    type="button"
                    role="treeitem"
                    aria-level={row.depth + 1}
                    aria-expanded={row.entry.kind === "directory"
                        ? isExpanded(row.entry.path)
                        : undefined}
                    aria-selected={currentPath === row.entry.path
                        ? "true"
                        : "false"}
                    aria-current={currentPath === row.entry.path
                        ? "true"
                        : undefined}
                    style:--depth={row.depth}
                    onclick={() => handleClick(row.entry)}
                    onkeydown={(event) => handleKeydown(event, index)}
                >
                    {#if row.entry.kind === "directory"}
                        <Icon
                            name={isExpanded(row.entry.path)
                                ? "chevronDown"
                                : "chevronRight"}
                            size="sm"
                        />
                        <Icon name="folder" size="sm" />
                    {:else}
                        <span class="dokk-file-tree__spacer" aria-hidden="true"
                        ></span>
                        <Icon name="fileText" size="sm" />
                    {/if}
                    <span class="dokk-file-tree__name">{row.entry.name}</span>
                </button>
            </li>
        {/each}
    </ul>
{/if}

<style>
    .dokk-file-tree {
        list-style: none;
        margin: 0;
        padding: var(--dokk-spacing-xs);
    }

    .dokk-file-tree__row {
        display: flex;
        align-items: center;
        gap: var(--dokk-spacing-tight);
        width: 100%;
        min-height: var(--dokk-controlSize-sm-height);
        padding: var(--dokk-spacing-xs) var(--dokk-spacing-snug);
        padding-left: calc(
            var(--dokk-spacing-snug) + var(--depth, 0) *
                var(--dokk-spacing-xlTight)
        );
        border: none;
        border-radius: var(--dokk-radius-lg);
        background: transparent;
        color: var(--dokk-semantic-onSurfaceSecondary);
        font: var(--dokk-style-subhead);
        text-align: left;
        cursor: pointer;
    }

    .dokk-file-tree__row:hover {
        background: var(--dokk-comp-sidebar-item-hover-bg);
        color: var(--dokk-semantic-onSurface);
    }

    .dokk-file-tree__row[aria-current="true"] {
        background: var(--dokk-comp-sidebar-item-active-bg);
        color: var(--dokk-semantic-onSurface);
    }

    .dokk-file-tree__row:focus-visible {
        outline: var(--dokk-borderWidth-focusRing) solid
            var(--dokk-semantic-focusRing);
        outline-offset: calc(var(--dokk-borderWidth-focusRing) * -1);
    }

    .dokk-file-tree__row :global(.dokk-icon) {
        flex-shrink: 0;
        color: var(--dokk-semantic-onSurfaceMuted);
    }

    .dokk-file-tree__spacer {
        width: var(--dokk-iconSize-sm);
        flex-shrink: 0;
    }

    .dokk-file-tree__name {
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .dokk-file-tree__skeleton {
        display: flex;
        flex-direction: column;
        gap: var(--dokk-spacing-xs);
        padding: var(--dokk-spacing-sm);
    }

    .dokk-file-tree__state {
        display: flex;
        align-items: center;
        justify-content: center;
        gap: var(--dokk-spacing-sm);
        padding: var(--dokk-spacing-lg);
        color: var(--dokk-semantic-onSurfaceMuted);
        font: var(--dokk-style-small);
        text-align: center;
    }

    .dokk-file-tree__retry {
        padding: var(--dokk-spacing-xs) var(--dokk-spacing-sm);
        border: none;
        border-radius: var(--dokk-radius-md);
        background: var(--dokk-comp-button-ghost-bg);
        color: var(--dokk-semantic-onSurface);
        font: var(--dokk-style-small);
        cursor: pointer;
    }

    .dokk-file-tree__retry:hover {
        background: var(--dokk-comp-button-ghost-hover-bg);
    }

    .dokk-file-tree__retry:focus-visible {
        outline: var(--dokk-borderWidth-focusRing) solid
            var(--dokk-semantic-focusRing);
        outline-offset: calc(var(--dokk-borderWidth-focusRing) * -1);
    }
</style>
