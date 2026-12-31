<script lang="ts">
    import IconButton from "../atoms/IconButton.svelte";
    import Input from "../atoms/Input.svelte";

    let {
        findQuery = $bindable(""),
        matchLabel = "",
        matchesEmpty = true,
        copied = false,
        wrap = false,
        onfindinput,
        onfindnext,
        oncopy,
        ontogglewrap,
    }: {
        findQuery?: string;
        matchLabel?: string;
        matchesEmpty?: boolean;
        copied?: boolean;
        wrap?: boolean;
        onfindinput?: () => void;
        onfindnext?: (delta: number) => void;
        oncopy?: () => void;
        ontogglewrap?: () => void;
    } = $props();
</script>

<div class="dokk-code-toolbar" role="toolbar" aria-label="Code viewer tools">
    <div class="dokk-code-toolbar__find">
        <Input
            type="text"
            bind:value={findQuery}
            placeholder="Find in file"
            ariaLabel="Find in file"
            size="xs"
            oninput={onfindinput}
        />
        <span class="dokk-code-toolbar__find-count" aria-live="polite"
            >{matchLabel}</span
        >
        <IconButton
            icon="chevronUp"
            label="Previous match"
            size="xs"
            disabled={matchesEmpty}
            onclick={() => onfindnext?.(-1)}
        />
        <IconButton
            icon="chevronDown"
            label="Next match"
            size="xs"
            disabled={matchesEmpty}
            onclick={() => onfindnext?.(1)}
        />
    </div>
    <div class="dokk-code-toolbar__actions">
        <IconButton
            icon="copy"
            label={copied ? "Copied" : "Copy file"}
            size="xs"
            onclick={oncopy}
        />
        <IconButton
            icon="terminal"
            label="Toggle line wrap"
            size="xs"
            pressed={wrap}
            onclick={ontogglewrap}
        />
    </div>
</div>

<style>
    .dokk-code-toolbar {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: var(--dokk-spacing-sm);
        padding: var(--dokk-spacing-xs) var(--dokk-spacing-sm);
        border-bottom: var(--dokk-hairline-width) solid
            var(--dokk-semantic-surfaceContainerHigh);
        background: var(--dokk-semantic-codeSurface);
    }

    .dokk-code-toolbar__find,
    .dokk-code-toolbar__actions {
        display: flex;
        align-items: center;
        gap: var(--dokk-spacing-xs);
    }

    .dokk-code-toolbar__find :global(.dokk-input-wrap) {
        width: calc(var(--dokk-spacing-nav) * 3 + var(--dokk-spacing-snug));
    }

    .dokk-code-toolbar__find-count {
        min-width: 3ch;
        font: var(--dokk-style-small);
        font-variant-numeric: tabular-nums;
        color: var(--dokk-semantic-onSurfaceMuted);
    }
</style>
