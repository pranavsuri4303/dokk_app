<script lang="ts">
  import Button from '../atoms/Button.svelte';
  import Icon from '../atoms/Icon.svelte';
  import type { ApprovalView } from '$lib/api/types';

  let {
    approval,
    busy = false,
    onallow,
    onreject
  }: {
    approval: ApprovalView;
    busy?: boolean;
    onallow: () => void;
    onreject: () => void;
  } = $props();
</script>

<div class="dokk-approval" role="group" aria-label="Approval required">
  <div class="dokk-approval__eyebrow">
    <Icon name="lock" size="sm" />
    <span>Approval needed</span>
  </div>
  <div class="dokk-approval__title">{approval.toolName}</div>
  {#if approval.subject}
    <code class="dokk-approval__command">{approval.subject}</code>
  {/if}
  <div class="dokk-approval__actions">
    <Button variant="primary" size="sm" onclick={onallow} disabled={busy} loading={busy}>
      Allow once
    </Button>
    <Button variant="destructive" size="sm" onclick={onreject} disabled={busy}>
      Reject
    </Button>
  </div>
</div>

<style>
  .dokk-approval {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-sm);
    padding: var(--dokk-spacing-md) var(--dokk-spacing-lg);
    border: var(--dokk-borderWidth-thin) solid var(--dokk-color-warning-400);
    border-radius: var(--dokk-radius-lg);
    background: var(--dokk-semantic-surfaceContainerHigh);
    color: var(--dokk-semantic-onSurface);
  }

  .dokk-approval__eyebrow {
    display: inline-flex;
    align-items: center;
    gap: var(--dokk-spacing-xs);
    font: var(--dokk-style-caption);
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--dokk-color-warning-400);
  }

  .dokk-approval__title {
    font: var(--dokk-style-bodyStrong);
  }

  .dokk-approval__command {
    padding: var(--dokk-spacing-xs) var(--dokk-spacing-sm);
    border-radius: var(--dokk-radius-md);
    background: var(--dokk-semantic-codeSurface);
    color: var(--dokk-semantic-onCodeSurface);
    font: var(--dokk-style-code);
    overflow-x: auto;
    white-space: nowrap;
  }

  .dokk-approval__actions {
    display: flex;
    gap: var(--dokk-spacing-sm);
    margin-top: var(--dokk-spacing-xs);
  }
</style>
