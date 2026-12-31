<script lang="ts">
    import IconButton from "../atoms/IconButton.svelte";
    import DocumentPreview, {
        type DocumentPreviewState,
    } from "./DocumentPreview.svelte";
    import { basename } from "$lib/files/kind";
    import type { WorkspaceFileStat } from "$lib/api/types";

    let {
        path,
        line = null,
        preview,
        stat = null,
        onclose,
        onretry,
        onloadmore,
    }: {
        path: string;
        line?: number | null;
        preview: DocumentPreviewState;
        stat?: WorkspaceFileStat | null;
        onclose?: () => void;
        onretry?: () => void;
        onloadmore?: () => void;
    } = $props();
</script>

<div class="dokk-files-preview">
    <div class="dokk-files-preview__header">
        <IconButton
            icon="x"
            label="Close preview"
            size="xs"
            onclick={onclose}
        />
        <span class="dokk-files-preview__name" title={path}>
            {basename(path)}
            {#if line !== null}<span class="dokk-files-preview__line"
                    >:{line}</span
                >{/if}
        </span>
    </div>
    <DocumentPreview {preview} {path} {line} {stat} {onretry} {onloadmore} />
</div>

<style>
    .dokk-files-preview {
        flex: 1;
        min-height: 0;
        display: flex;
        flex-direction: column;
        overflow: hidden;
    }

    .dokk-files-preview__header {
        display: flex;
        align-items: center;
        gap: var(--dokk-spacing-xs);
        padding: var(--dokk-spacing-xs) var(--dokk-spacing-sm);
        border-bottom: var(--dokk-hairline-width) solid
            var(--dokk-semantic-surfaceContainerHigh);
        flex-shrink: 0;
    }

    .dokk-files-preview__name {
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
        font: var(--dokk-style-small);
        color: var(--dokk-semantic-onSurface);
    }

    .dokk-files-preview__line {
        color: var(--dokk-semantic-onSurfaceMuted);
    }
</style>
