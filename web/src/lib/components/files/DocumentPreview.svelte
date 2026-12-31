<script module lang="ts">
    export type DocumentPreviewState =
        | { status: "idle" }
        | { status: "loading" }
        | { status: "error"; message: string }
        | { status: "unsupported"; message: string; extension: string }
        | { status: "markdown"; html: string; version: string }
        | {
              status: "text";
              lines: string[];
              startLine: number;
              eof: boolean;
              version: string;
              bytes: number;
              diff: boolean;
              loadingMore: boolean;
          }
        | {
              status: "table";
              rows: string[][];
              version: string;
              truncated: boolean;
          }
        | { status: "image"; url: string; version: string }
        | { status: "pdf"; url: string; version: string };
</script>

<script lang="ts">
    import Icon from "../atoms/Icon.svelte";
    import Skeleton from "../atoms/Skeleton.svelte";
    import CodeViewer from "./CodeViewer.svelte";
    import { basename } from "$lib/files/kind";
    import type { WorkspaceFileStat } from "$lib/api/types";

    let {
        preview,
        path = null,
        line = null,
        stat = null,
        onretry,
        onloadmore,
    }: {
        preview: DocumentPreviewState;
        path?: string | null;
        line?: number | null;
        stat?: WorkspaceFileStat | null;
        onretry?: () => void;
        onloadmore?: () => void;
    } = $props();

    const fileName = $derived(path ? basename(path) : "");
</script>

{#if preview.status === "loading"}
    <div
        class="dokk-preview__skeleton"
        role="status"
        aria-label="Loading preview"
    >
        <Skeleton width="40%" height="var(--dokk-font-size-body)" />
        <Skeleton width="92%" height="var(--dokk-font-size-small)" />
        <Skeleton width="88%" height="var(--dokk-font-size-small)" />
        <Skeleton width="76%" height="var(--dokk-font-size-small)" />
        <Skeleton width="84%" height="var(--dokk-font-size-small)" />
    </div>
{:else if preview.status === "error"}
    <div class="dokk-preview__state" role="alert">
        <Icon name="alertTriangle" size="lg" />
        <p class="dokk-preview__error-text">{preview.message}</p>
        {#if path && onretry}
            <button class="dokk-preview__retry" type="button" onclick={onretry}
                >Retry</button
            >
        {/if}
    </div>
{:else if preview.status === "unsupported"}
    <div class="dokk-preview__state">
        <Icon name="fileText" size="lg" />
        <p class="dokk-preview__error-text">{preview.message}</p>
        {#if preview.extension}
            <span class="dokk-preview__meta">.{preview.extension}</span>
        {/if}
    </div>
{:else if preview.status === "markdown"}
    <div class="dokk-preview__markdown">
        <!-- sanitized by DOMPurify before it reaches this template -->
        {@html preview.html}
    </div>
{:else if preview.status === "table"}
    <div class="dokk-preview__table-wrap">
        <table class="dokk-preview__table">
            <tbody>
                {#each preview.rows.slice(0, 1000) as row, rowIndex (rowIndex)}
                    <tr>
                        {#each row as cell, cellIndex (cellIndex)}
                            {#if rowIndex === 0}
                                <th scope="col">{cell}</th>
                            {:else}
                                <td>{cell}</td>
                            {/if}
                        {/each}
                    </tr>
                {/each}
            </tbody>
        </table>
        {#if preview.truncated || preview.rows.length > 1000}
            <div class="dokk-preview__meta">
                Showing first {Math.min(preview.rows.length, 1000)} rows.
            </div>
        {/if}
    </div>
{:else if preview.status === "image"}
    <div class="dokk-preview__media">
        <img class="dokk-preview__img" src={preview.url} alt={fileName} />
    </div>
{:else if preview.status === "pdf"}
    <div class="dokk-preview__media">
        <iframe
            class="dokk-preview__pdf"
            src={preview.url}
            title={`${fileName} preview`}
        ></iframe>
    </div>
{:else if preview.status === "text"}
    <CodeViewer
        lines={preview.lines}
        startLine={preview.startLine}
        diff={preview.diff}
        highlightLine={line}
        eof={preview.eof}
        loadingMore={preview.loadingMore}
        {onloadmore}
    />
{:else}
    <div class="dokk-preview__state">
        <Icon name="fileText" size="lg" />
        <span>Select a file to preview it.</span>
    </div>
{/if}

{#if preview.status !== "idle" && preview.status !== "loading" && preview.status !== "error" && stat}
    <div class="dokk-preview__footer" aria-label="File details">
        <span>{stat.version}</span>
        {#if stat.bytes !== undefined}
            <span>{stat.bytes} bytes</span>
        {/if}
    </div>
{/if}

<style>
    .dokk-preview__skeleton {
        display: flex;
        flex-direction: column;
        gap: var(--dokk-spacing-sm);
        padding: var(--dokk-spacing-md);
    }

    .dokk-preview__state {
        display: flex;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        gap: var(--dokk-spacing-md);
        padding: var(--dokk-spacing-xl) var(--dokk-spacing-md);
        text-align: center;
        color: var(--dokk-semantic-onSurfaceMuted);
        font: var(--dokk-style-small);
    }

    .dokk-preview__error-text {
        margin: 0;
        color: var(--dokk-semantic-onSurface);
    }

    .dokk-preview__retry {
        padding: var(--dokk-spacing-xs) var(--dokk-spacing-md);
        border-radius: var(--dokk-radius-md);
        background: var(--dokk-comp-button-secondary-bg);
        color: var(--dokk-comp-button-secondary-fg);
        border: var(--dokk-hairline-width) solid
            var(--dokk-comp-button-secondary-border);
        font: var(--dokk-style-small);
        cursor: pointer;
    }

    .dokk-preview__meta {
        padding: var(--dokk-spacing-xs) var(--dokk-spacing-md);
        color: var(--dokk-semantic-onSurfaceMuted);
        font: var(--dokk-style-small);
    }

    .dokk-preview__retry:focus-visible {
        outline: var(--dokk-borderWidth-focusRing) solid
            var(--dokk-semantic-focusRing);
        outline-offset: calc(var(--dokk-borderWidth-focusRing) * -1);
    }

    .dokk-preview__markdown {
        padding: var(--dokk-spacing-sm) var(--dokk-spacing-md);
        overflow: auto;
        color: var(--dokk-semantic-onSurface);
        font: var(--dokk-style-body);
        line-height: var(--dokk-lineHeight-bodyRelaxed);
    }

    .dokk-preview__markdown :global(h1),
    .dokk-preview__markdown :global(h2),
    .dokk-preview__markdown :global(h3) {
        margin: var(--dokk-spacing-md) 0 var(--dokk-spacing-sm);
        color: var(--dokk-semantic-onSurface);
    }

    .dokk-preview__markdown :global(p) {
        margin: 0 0 var(--dokk-spacing-sm);
    }

    .dokk-preview__markdown :global(pre) {
        padding: var(--dokk-spacing-sm);
        border-radius: var(--dokk-radius-xl);
        background: var(--dokk-semantic-codeSurface);
        color: var(--dokk-semantic-onCodeSurface);
        overflow: auto;
    }

    .dokk-preview__markdown :global(code) {
        font: var(--dokk-style-code);
    }

    .dokk-preview__markdown :global(a) {
        color: var(--dokk-semantic-accent);
    }

    .dokk-preview__table-wrap {
        overflow: auto;
        flex: 1;
        min-height: 0;
    }

    .dokk-preview__table {
        width: 100%;
        border-collapse: collapse;
        font: var(--dokk-style-small);
        color: var(--dokk-semantic-onSurface);
    }

    .dokk-preview__table :global(th),
    .dokk-preview__table :global(td) {
        padding: var(--dokk-spacing-xs) var(--dokk-spacing-sm);
        border-bottom: var(--dokk-hairline-width) solid
            var(--dokk-semantic-surfaceContainerHigh);
        text-align: left;
        white-space: nowrap;
    }

    .dokk-preview__table :global(th) {
        position: sticky;
        top: 0;
        background: var(--dokk-semantic-surfaceContainer);
        color: var(--dokk-semantic-onSurfaceSecondary);
    }

    .dokk-preview__media {
        flex: 1;
        min-height: 0;
        display: flex;
        align-items: center;
        justify-content: center;
        overflow: auto;
        padding: var(--dokk-spacing-sm);
    }

    .dokk-preview__img {
        max-width: 100%;
        max-height: 100%;
        object-fit: contain;
    }

    .dokk-preview__pdf {
        width: 100%;
        height: 100%;
        min-height: var(--dokk-component-toolCallCard-detail-max-height);
        border: none;
        background: var(--dokk-semantic-surface);
    }

    .dokk-preview__footer {
        display: flex;
        justify-content: space-between;
        gap: var(--dokk-spacing-sm);
        padding: var(--dokk-spacing-xs) var(--dokk-spacing-md);
        border-top: var(--dokk-hairline-width) solid
            var(--dokk-semantic-surfaceContainerHigh);
        color: var(--dokk-semantic-onSurfaceMuted);
        font: var(--dokk-style-small);
    }
</style>
