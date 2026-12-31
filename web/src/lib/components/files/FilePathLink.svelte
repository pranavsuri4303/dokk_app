<script lang="ts">
    import Icon from "../atoms/Icon.svelte";
    import { basename } from "$lib/files/kind";

    let {
        path = "",
        line = null,
        onopenfile,
    }: {
        path: string;
        line?: number | null;
        onopenfile?: (path: string, line: number | null) => void;
    } = $props();

    const label = $derived(line ? `${path}:${line}` : path);
    const display = $derived(
        line ? `${basename(path)}:${line}` : basename(path),
    );
</script>

<button
    class="dokk-file-link"
    type="button"
    title={`Open ${label} in Files`}
    aria-label={`Open ${label} in Files`}
    onclick={() => onopenfile?.(path, line)}
>
    <Icon name="fileText" size="sm" />
    <span class="dokk-file-link__label">{display}</span>
</button>

<style>
    .dokk-file-link {
        display: inline-flex;
        align-items: center;
        gap: var(--dokk-spacing-xs);
        max-width: 100%;
        padding: var(--dokk-spacing-xs) var(--dokk-spacing-sm);
        border-radius: var(--dokk-radius-md);
        border: var(--dokk-hairline-width) solid
            var(--dokk-semantic-surfaceContainerHigh);
        background: var(--dokk-semantic-codeSurface);
        color: var(--dokk-semantic-onCodeSurface);
        font: var(--dokk-style-code);
        cursor: pointer;
        vertical-align: baseline;
    }

    .dokk-file-link:hover {
        background: var(--dokk-comp-sidebar-item-hover-bg);
        color: var(--dokk-semantic-onSurface);
    }

    .dokk-file-link:focus-visible {
        outline: var(--dokk-borderWidth-focusRing) solid
            var(--dokk-semantic-focusRing);
        outline-offset: calc(var(--dokk-borderWidth-focusRing) * -1);
    }

    .dokk-file-link__label {
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }
</style>
