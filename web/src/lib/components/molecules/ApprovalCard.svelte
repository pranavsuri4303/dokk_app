<script lang="ts">
    import Button from "../atoms/Button.svelte";
    import StateDot from "./StateDot.svelte";
    import type { ApprovalView } from "$lib/api/types";

    let {
        approval,
        busy = false,
        onallow,
        onreject,
    }: {
        approval: ApprovalView;
        busy?: boolean;
        onallow: () => void;
        onreject: () => void;
    } = $props();
</script>

<div
    class="dokk-approval"
    role="group"
    aria-label="Approval required"
    aria-busy={busy}
>
    <div class="dokk-approval__strip">
        <StateDot state={busy ? "ongoing" : "warning"} />
        <span>Waiting for approval</span>
    </div>
    <div class="dokk-approval__body">
        <div class="dokk-approval__headline">{approval.toolName}</div>
        {#if approval.subject}
            <code class="dokk-approval__command">{approval.subject}</code>
        {/if}
    </div>
    <div class="dokk-approval__actions">
        <Button
            variant="secondary"
            size="sm"
            onclick={onreject}
            disabled={busy}
        >
            Reject
        </Button>
        <Button
            variant="primary"
            size="sm"
            onclick={onallow}
            disabled={busy}
            loading={busy}
        >
            Allow once
        </Button>
    </div>
</div>

<style>
    .dokk-approval {
        overflow: hidden;
        width: 100%;
        border: var(--dokk-component-approvalCard-border-width) solid
            var(--dokk-semantic-statusWarnPrimary);
        border-radius: var(--dokk-radius-xxl);
        background: var(--dokk-comp-input-bg);
        box-shadow: var(--dokk-elevation-shadow-level2);
        color: var(--dokk-semantic-onSurface);
    }

    .dokk-approval__strip {
        display: flex;
        align-items: center;
        gap: var(--dokk-spacing-sm);
        padding: var(--dokk-component-approvalCard-strip-padding-y)
            var(--dokk-component-approvalCard-strip-padding-x);
        background: var(--dokk-semantic-statusWarn);
        color: var(--dokk-semantic-onStatusWarn);
        font: var(--dokk-style-subhead);
        line-height: var(--dokk-lineHeight-subheadTight);
    }

    .dokk-approval__body {
        display: flex;
        flex-direction: column;
        gap: var(--dokk-spacing-tight);
        box-sizing: border-box;
        max-height: var(--dokk-layout-composer-textMaxHeight);
        overflow-y: auto;
        padding: var(--dokk-spacing-md)
            var(--dokk-component-approvalCard-padding) var(--dokk-spacing-none);
    }

    .dokk-approval__headline {
        color: var(--dokk-semantic-onSurface);
        font: var(--dokk-style-callout);
        line-height: var(--dokk-lineHeight-callout);
    }

    .dokk-approval__command {
        color: var(--dokk-semantic-onSurfaceTertiary);
        font-family: var(--dokk-font-family-mono);
        font-size: var(--dokk-font-size-subhead);
        line-height: var(--dokk-lineHeight-subhead);
        word-break: break-all;
    }

    .dokk-approval__actions {
        display: flex;
        align-items: center;
        justify-content: flex-end;
        gap: var(--dokk-spacing-sm);
        padding: var(--dokk-spacing-mdPlus)
            var(--dokk-component-approvalCard-padding);
    }
</style>
