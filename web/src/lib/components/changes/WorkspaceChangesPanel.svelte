<script lang="ts">
    import Icon from "../atoms/Icon.svelte";
    import IconButton from "../atoms/IconButton.svelte";
    import Spinner from "../atoms/Spinner.svelte";
    import Skeleton from "../atoms/Skeleton.svelte";
    import Badge from "../atoms/Badge.svelte";
    import CodeViewer from "../files/CodeViewer.svelte";
    import { basename } from "$lib/files/kind";
    import type { WorkspaceChangeDiff, WorkspaceChanges } from "$lib/api/types";

    let {
        workspaceSelected = false,
        changes = null,
        loading = false,
        error = null,
        selectedPath = null,
        diff = null,
        diffLoading = false,
        diffError = null,
        includeUntracked = true,
        onrefresh,
        onopendiff,
        onclosediff,
        onuntrackedchange,
        onopenfile,
    }: {
        workspaceSelected?: boolean;
        changes?: WorkspaceChanges | null;
        loading?: boolean;
        error?: string | null;
        selectedPath?: string | null;
        diff?: WorkspaceChangeDiff | null;
        diffLoading?: boolean;
        diffError?: string | null;
        includeUntracked?: boolean;
        onrefresh?: () => void;
        onopendiff?: (path: string) => void;
        onclosediff?: () => void;
        onuntrackedchange?: (value: boolean) => void;
        onopenfile?: (path: string) => void;
    } = $props();

    const files = $derived(changes?.files ?? []);
    const diffLines = $derived(
        diff && !diff.binary ? diff.diff.split("\n") : [],
    );
    const skeletonRows = [0, 1, 2, 3, 4];

    function statusVariant(
        status: string,
    ): "success" | "danger" | "warning" | "info" | "default" {
        switch (status) {
            case "added":
                return "success";
            case "deleted":
                return "danger";
            case "modified":
            case "renamed":
            case "copied":
                return "info";
            case "conflicted":
                return "warning";
            default:
                return "default";
        }
    }
</script>

<div class="dokk-changes">
    {#if !workspaceSelected}
        <div class="dokk-changes__state">
            Select a workspace to view changes.
        </div>
    {:else if loading && changes === null}
        <div
            class="dokk-changes__skeleton"
            role="status"
            aria-label="Loading changes"
        >
            {#each skeletonRows as row (row)}
                <Skeleton
                    width={row % 2 === 0 ? "88%" : "70%"}
                    height="var(--dokk-iconSize-lg)"
                />
            {/each}
        </div>
    {:else if error}
        <div class="dokk-changes__state" role="alert">
            <span>{error}</span>
            {#if onrefresh}
                <button
                    class="dokk-changes__retry"
                    type="button"
                    onclick={onrefresh}>Retry</button
                >
            {/if}
        </div>
    {:else if changes && !changes.git}
        <div class="dokk-changes__state">
            <Icon name="alert" size="md" />
            <p class="dokk-changes__notice">
                This workspace is not a git repository.
            </p>
        </div>
    {:else if changes && files.length === 0}
        <div class="dokk-changes__state">No changes.</div>
    {:else if changes}
        <div class="dokk-changes__meta">
            {#if changes.branch}
                <span class="dokk-changes__branch" title={changes.head ?? ""}>
                    <Icon name="code" size="sm" />
                    {changes.branch}
                </span>
            {/if}
            <label class="dokk-changes__toggle">
                <input
                    type="checkbox"
                    checked={includeUntracked}
                    onchange={() => onuntrackedchange?.(!includeUntracked)}
                />
                <span>Untracked</span>
            </label>
            <span class="dokk-changes__spacer"></span>
            <IconButton
                icon="refresh"
                label="Refresh changes"
                size="sm"
                onclick={onrefresh}
            />
        </div>

        <div class="dokk-changes__split">
            <ul class="dokk-changes__list" aria-label="Changed files">
                {#each files as file (file.path)}
                    <li>
                        <button
                            class="dokk-changes__row"
                            type="button"
                            aria-current={selectedPath === file.path
                                ? "true"
                                : undefined}
                            onclick={() => onopendiff?.(file.path)}
                        >
                            <Badge variant={statusVariant(file.status)}>
                                {file.status}
                            </Badge>
                            <span class="dokk-changes__path" title={file.path}>
                                {file.path}
                            </span>
                            <span
                                class="dokk-changes__counts"
                                aria-hidden="true"
                            >
                                {#if file.additions !== undefined}
                                    <span class="dokk-changes__adds"
                                        >+{file.additions}</span
                                    >
                                {/if}
                                {#if file.deletions !== undefined}
                                    <span class="dokk-changes__dels"
                                        >-{file.deletions}</span
                                    >
                                {/if}
                            </span>
                        </button>
                    </li>
                {/each}
                {#if changes.truncated}
                    <li class="dokk-changes__truncated">Changes truncated.</li>
                {/if}
            </ul>

            {#if selectedPath}
                <div class="dokk-changes__diff">
                    <div class="dokk-changes__diff-header">
                        <span
                            class="dokk-changes__diff-name"
                            title={selectedPath}
                        >
                            {basename(selectedPath)}
                        </span>
                        {#if onopenfile}
                            <IconButton
                                icon="fileText"
                                label={`Open ${selectedPath} in Files`}
                                size="xs"
                                onclick={() => onopenfile(selectedPath)}
                            />
                        {/if}
                        <IconButton
                            icon="x"
                            label="Close diff"
                            size="xs"
                            onclick={onclosediff}
                        />
                    </div>
                    {#if diffLoading}
                        <div class="dokk-changes__state" role="status">
                            <Spinner size="sm" />
                        </div>
                    {:else if diffError}
                        <div class="dokk-changes__state" role="alert">
                            {diffError}
                        </div>
                    {:else if diff && diff.binary}
                        <div class="dokk-changes__state">Binary file.</div>
                    {:else if diff}
                        <CodeViewer
                            lines={diffLines}
                            startLine={1}
                            diff={true}
                            eof={true}
                        />
                    {/if}
                </div>
            {/if}
        </div>
    {/if}
</div>

<style>
    .dokk-changes {
        display: flex;
        flex-direction: column;
        flex: 1;
        min-height: 0;
    }

    .dokk-changes__skeleton {
        display: flex;
        flex-direction: column;
        gap: var(--dokk-spacing-xs);
        padding: var(--dokk-spacing-sm);
    }

    .dokk-changes__state {
        display: flex;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        gap: var(--dokk-spacing-sm);
        padding: var(--dokk-spacing-lg);
        color: var(--dokk-semantic-onSurfaceMuted);
        font: var(--dokk-style-small);
        text-align: center;
    }

    .dokk-changes__state :global(.dokk-icon) {
        color: var(--dokk-semantic-onSurfaceMuted);
    }

    .dokk-changes__notice {
        margin: 0;
        color: var(--dokk-semantic-onSurfaceSecondary);
    }

    .dokk-changes__retry {
        padding: var(--dokk-spacing-xs) var(--dokk-spacing-sm);
        border: none;
        border-radius: var(--dokk-radius-md);
        background: var(--dokk-comp-button-ghost-bg);
        color: var(--dokk-semantic-onSurface);
        font: var(--dokk-style-small);
        cursor: pointer;
    }

    .dokk-changes__meta {
        display: flex;
        align-items: center;
        gap: var(--dokk-spacing-sm);
        padding: var(--dokk-spacing-xs) var(--dokk-spacing-md);
        border-bottom: var(--dokk-hairline-width) solid
            var(--dokk-semantic-surfaceContainerHigh);
    }

    .dokk-changes__branch {
        display: inline-flex;
        align-items: center;
        gap: var(--dokk-spacing-xs);
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
        font: var(--dokk-style-small);
        color: var(--dokk-semantic-onSurfaceSecondary);
    }

    .dokk-changes__branch :global(.dokk-icon) {
        color: var(--dokk-semantic-onSurfaceMuted);
        flex-shrink: 0;
    }

    .dokk-changes__toggle {
        display: inline-flex;
        align-items: center;
        gap: var(--dokk-spacing-xs);
        font: var(--dokk-style-small);
        color: var(--dokk-semantic-onSurfaceSecondary);
        cursor: pointer;
        white-space: nowrap;
    }

    .dokk-changes__toggle input {
        accent-color: var(--dokk-semantic-accent);
        margin: 0;
    }

    .dokk-changes__spacer {
        flex: 1;
    }

    .dokk-changes__split {
        flex: 1;
        min-height: 0;
        display: flex;
    }

    .dokk-changes__list {
        flex: 0 0 40%;
        min-width: 0;
        margin: 0;
        padding: var(--dokk-spacing-xs);
        list-style: none;
        overflow-y: auto;
        border-right: var(--dokk-hairline-width) solid
            var(--dokk-semantic-surfaceContainerHigh);
    }

    .dokk-changes__row {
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

    .dokk-changes__row:hover {
        background: var(--dokk-comp-sidebar-item-hover-bg);
        color: var(--dokk-semantic-onSurface);
    }

    .dokk-changes__row[aria-current="true"] {
        background: var(--dokk-comp-sidebar-item-active-bg);
        color: var(--dokk-semantic-onSurface);
    }

    .dokk-changes__path {
        flex: 1;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .dokk-changes__counts {
        display: inline-flex;
        gap: var(--dokk-spacing-xs);
        flex-shrink: 0;
        font: var(--dokk-style-small);
    }

    .dokk-changes__adds {
        color: var(--dokk-color-success-400);
    }

    .dokk-changes__dels {
        color: var(--dokk-color-danger-400);
    }

    .dokk-changes__truncated {
        padding: var(--dokk-spacing-sm);
        color: var(--dokk-semantic-onSurfaceMuted);
        font: var(--dokk-style-small);
        text-align: center;
    }

    .dokk-changes__diff {
        flex: 1;
        min-width: 0;
        min-height: 0;
        display: flex;
        flex-direction: column;
        overflow: hidden;
    }

    .dokk-changes__diff-header {
        display: flex;
        align-items: center;
        gap: var(--dokk-spacing-xs);
        padding: var(--dokk-spacing-xs) var(--dokk-spacing-sm);
        border-bottom: var(--dokk-hairline-width) solid
            var(--dokk-semantic-surfaceContainerHigh);
        flex-shrink: 0;
    }

    .dokk-changes__diff-name {
        flex: 1;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
        font: var(--dokk-style-small);
        color: var(--dokk-semantic-onSurface);
    }

    .dokk-changes__row:focus-visible,
    .dokk-changes__retry:focus-visible {
        outline: var(--dokk-borderWidth-focusRing) solid
            var(--dokk-semantic-focusRing);
        outline-offset: calc(var(--dokk-borderWidth-focusRing) * -1);
    }
</style>
