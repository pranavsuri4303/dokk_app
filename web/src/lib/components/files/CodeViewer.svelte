<script lang="ts">
    import Spinner from "../atoms/Spinner.svelte";
    import CodeViewerToolbar from "./CodeViewerToolbar.svelte";
    import CodeViewerBody from "./CodeViewerBody.svelte";

    let {
        lines = [],
        startLine = 1,
        diff = false,
        highlightLine = null,
        eof = true,
        loadingMore = false,
        onloadmore,
    }: {
        lines: string[];
        startLine?: number;
        diff?: boolean;
        highlightLine?: number | null;
        eof?: boolean;
        loadingMore?: boolean;
        onloadmore?: () => void;
    } = $props();

    let wrap = $state(false);
    let findQuery = $state("");
    let activeMatch = $state(0);
    let copied = $state(false);
    let codeEl: HTMLElement | undefined = $state();

    const findQueryLower = $derived(findQuery.toLowerCase());

    const matches = $derived.by(() => {
        if (!findQueryLower) return [] as number[];
        const found: number[] = [];
        for (let i = 0; i < lines.length; i += 1) {
            const lower = lines[i].toLowerCase();
            let pos = 0;
            while (true) {
                const at = lower.indexOf(findQueryLower, pos);
                if (at < 0) break;
                found.push(i);
                pos = at + findQueryLower.length;
            }
        }
        return found;
    });

    const activeMatchLine = $derived(matches[activeMatch]);
    const matchLabel = $derived(
        findQuery
            ? `${matches.length ? activeMatch + 1 : 0}/${matches.length}`
            : "",
    );

    $effect(() => {
        const index = activeMatchLine ?? matches[0];
        if (index === undefined) return;
        const el = codeEl?.querySelector(`[data-line="${startLine + index}"]`);
        el?.scrollIntoView({ block: "center" });
    });

    async function copyAll(): Promise<void> {
        try {
            await navigator.clipboard.writeText(lines.join("\n"));
            copied = true;
            setTimeout(() => (copied = false), 1500);
        } catch {
            // clipboard unavailable
        }
    }

    function findNext(delta: number): void {
        if (matches.length === 0) return;
        activeMatch = (activeMatch + delta + matches.length) % matches.length;
    }

    function onFindInput(): void {
        activeMatch = 0;
    }
</script>

<div class="dokk-code" data-wrap={wrap}>
    <CodeViewerToolbar
        bind:findQuery
        {matchLabel}
        matchesEmpty={matches.length === 0}
        {copied}
        {wrap}
        onfindinput={onFindInput}
        onfindnext={findNext}
        oncopy={copyAll}
        ontogglewrap={() => (wrap = !wrap)}
    />

    <CodeViewerBody
        {lines}
        {startLine}
        {diff}
        {highlightLine}
        {wrap}
        {findQuery}
        {activeMatchLine}
        bind:codeEl
    />

    {#if !eof}
        <div class="dokk-code__more">
            {#if loadingMore}
                <Spinner size="sm" />
                <span class="sr-only">Loading more</span>
            {:else}
                <button
                    class="dokk-code__more-btn"
                    type="button"
                    onclick={onloadmore}
                >
                    Load more
                </button>
            {/if}
        </div>
    {/if}
</div>

<style>
    .dokk-code {
        display: flex;
        flex-direction: column;
        min-height: 0;
        overflow: hidden;
        border-radius: var(--dokk-radius-xl);
        font: var(--dokk-style-codeBlock);
        color: var(--dokk-semantic-onCodeSurface);
        background: var(--dokk-semantic-codeSurface);
    }

    .dokk-code__more {
        display: flex;
        align-items: center;
        justify-content: center;
        padding: var(--dokk-spacing-sm);
        border-top: var(--dokk-hairline-width) solid
            var(--dokk-semantic-surfaceContainerHigh);
    }

    .dokk-code__more-btn {
        padding: var(--dokk-spacing-xs) var(--dokk-spacing-sm);
        border: none;
        border-radius: var(--dokk-radius-md);
        background: var(--dokk-comp-button-ghost-bg);
        color: var(--dokk-comp-button-ghost-fg);
        font: var(--dokk-style-small);
        cursor: pointer;
    }

    .dokk-code__more-btn:hover {
        background: var(--dokk-comp-button-ghost-hover-bg);
        color: var(--dokk-semantic-onSurface);
    }

    .dokk-code__more-btn:focus-visible {
        outline: var(--dokk-borderWidth-focusRing) solid
            var(--dokk-semantic-focusRing);
        outline-offset: calc(var(--dokk-borderWidth-focusRing) * -1);
    }
</style>
