<script lang="ts">
    let {
        lines = [],
        startLine = 1,
        diff = false,
        highlightLine = null,
        wrap = false,
        findQuery = "",
        activeMatchLine,
        codeEl = $bindable(),
    }: {
        lines?: string[];
        startLine?: number;
        diff?: boolean;
        highlightLine?: number | null;
        wrap?: boolean;
        findQuery?: string;
        activeMatchLine?: number;
        codeEl?: HTMLElement;
    } = $props();

    const findQueryLower = $derived(findQuery.toLowerCase());

    function lineParts(line: string): { text: string; match: boolean }[] {
        if (!findQueryLower) return [{ text: line, match: false }];
        const lower = line.toLowerCase();
        const parts: { text: string; match: boolean }[] = [];
        let pos = 0;
        while (true) {
            const at = lower.indexOf(findQueryLower, pos);
            if (at < 0) break;
            if (at > pos)
                parts.push({ text: line.slice(pos, at), match: false });
            parts.push({
                text: line.slice(at, at + findQueryLower.length),
                match: true,
            });
            pos = at + findQueryLower.length;
        }
        if (pos < line.length)
            parts.push({ text: line.slice(pos), match: false });
        return parts;
    }

    function diffClass(line: string): string {
        if (!diff) return "";
        if (
            line.startsWith("diff ") ||
            line.startsWith("index ") ||
            line.startsWith("@@") ||
            line.startsWith("+++") ||
            line.startsWith("---")
        ) {
            return "meta";
        }
        if (line.startsWith("+")) return "add";
        if (line.startsWith("-")) return "del";
        return "";
    }
</script>

<div
    class="dokk-code-body"
    data-wrap={wrap}
    bind:this={codeEl}
    role="group"
    aria-label="Code"
>
    {#each lines as line, index (index)}
        <div
            class="dokk-code-body__line"
            data-line={startLine + index}
            data-diff={diffClass(line) || undefined}
            data-highlight={highlightLine !== null &&
                highlightLine === startLine + index}
            data-find-active={findQueryLower !== "" &&
            activeMatchLine !== undefined &&
            activeMatchLine === index
                ? true
                : undefined}
        >
            <span class="dokk-code-body__num" aria-hidden="true"
                >{startLine + index}</span
            >
            <span class="dokk-code-body__text">
                {#each lineParts(line) as part, partIndex (partIndex)}
                    {#if part.match}
                        <mark class="dokk-code-body__mark">{part.text}</mark>
                    {:else}
                        {part.text}
                    {/if}
                {/each}
                {#if index === lines.length - 1 && lines.length > 0}
                    <br />
                {/if}
            </span>
        </div>
    {/each}
    {#if lines.length === 0}
        <div class="dokk-code-body__empty">File is empty.</div>
    {/if}
</div>

<style>
    .dokk-code-body {
        flex: 1;
        min-height: 0;
        overflow: auto;
        padding: var(--dokk-spacing-xs) 0 var(--dokk-spacing-sm);
    }

    .dokk-code-body__line {
        display: flex;
        min-height: var(--dokk-lineHeight-codeWide);
        line-height: var(--dokk-lineHeight-codeWide);
    }

    .dokk-code-body__line[data-diff="add"] {
        background: var(--dokk-comp-code-diff-add-bg);
    }

    .dokk-code-body__line[data-diff="del"] {
        background: var(--dokk-comp-code-diff-del-bg);
    }

    .dokk-code-body__line[data-diff="meta"] {
        color: var(--dokk-semantic-onSurfaceMuted);
        font-style: italic;
    }

    .dokk-code-body__line[data-highlight="true"] {
        box-shadow: inset var(--dokk-spacing-hair) 0 0
            var(--dokk-semantic-accent);
        background: var(--dokk-comp-sidebar-item-active-bg);
    }

    .dokk-code-body__line[data-find-active="true"] {
        box-shadow: inset 0 0 0 var(--dokk-borderWidth-thin)
            var(--dokk-comp-code-find-mark-fg);
    }

    .dokk-code-body__line[data-highlight="true"][data-find-active="true"] {
        box-shadow:
            inset var(--dokk-spacing-hair) 0 0 var(--dokk-semantic-accent),
            inset 0 0 0 var(--dokk-borderWidth-thin)
                var(--dokk-comp-code-find-mark-fg);
    }

    .dokk-code-body__num {
        flex-shrink: 0;
        width: var(--dokk-component-codeViewer-line-number-width);
        padding: 0 var(--dokk-spacing-sm);
        text-align: right;
        font-variant-numeric: tabular-nums;
        color: var(--dokk-semantic-onSurfaceMuted);
        user-select: none;
        border-right: var(--dokk-hairline-width) solid
            var(--dokk-semantic-surfaceContainerHigh);
    }

    .dokk-code-body__text {
        flex: 1;
        min-width: 0;
        padding: 0 var(--dokk-spacing-sm);
        white-space: pre;
    }

    .dokk-code-body[data-wrap="true"] .dokk-code-body__text {
        white-space: pre-wrap;
        word-break: break-word;
    }

    .dokk-code-body__mark {
        margin: 0;
        padding: 0 var(--dokk-borderWidth-thin);
        background: var(--dokk-comp-code-find-mark-bg);
        color: var(--dokk-comp-code-find-mark-fg);
        border-radius: var(--dokk-radius-sm);
    }

    .dokk-code-body__line[data-find-active="true"] .dokk-code-body__mark {
        outline: var(--dokk-borderWidth-thin) solid
            var(--dokk-comp-code-find-mark-fg);
        outline-offset: 0;
    }

    .dokk-code-body__empty {
        padding: var(--dokk-spacing-md);
        color: var(--dokk-semantic-onSurfaceMuted);
        font: var(--dokk-style-body);
    }
</style>
