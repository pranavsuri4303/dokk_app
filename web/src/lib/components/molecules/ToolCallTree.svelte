<script lang="ts">
  import type { Snippet } from 'svelte';

  let {
    children,
    nested,
    omitted = 0,
    omittedLabel,
    onShowMore,
  }: {
    children?: Snippet;
    nested?: Snippet;
    omitted?: number;
    omittedLabel?: string;
    onShowMore?: () => void;
  } = $props();

  const showOmitted = $derived(omitted > 0);
  const omittedText = $derived(omittedLabel ?? `${omitted} more`);

  function reveal() {
    onShowMore?.();
  }

  function revealFromKeyboard(event: KeyboardEvent) {
    if (event.key !== 'Enter' && event.key !== ' ') return;
    event.preventDefault();
    reveal();
  }
</script>

<div class="dokk-tool-call-tree">
  <div class="dokk-tool-call-tree__rows">
    {#if children}
      {@render children()}
    {/if}
    {#if nested}
      <div class="dokk-tool-call-tree__nested">
        <div class="dokk-tool-call-tree__rows">
          {@render nested()}
        </div>
      </div>
    {/if}
    {#if showOmitted}
      <div
        class="dokk-tool-call-tree__omission"
        data-subcalls-omitted={omitted}
        role="button"
        tabindex="0"
        onclick={reveal}
        onkeydown={revealFromKeyboard}
      >
        {omittedText}
      </div>
    {/if}
  </div>
</div>

<style>
  .dokk-tool-call-tree {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .dokk-tool-call-tree__rows {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-component-toolCallCard-nested-gap);
  }

  .dokk-tool-call-tree__nested {
    margin: var(--dokk-component-toolCallCard-nested-gap) 0
      var(--dokk-spacing-xxxs) var(--dokk-component-toolCallCard-nested-indent);
    padding-left: var(--dokk-component-toolCallCard-nested-padding-left);
    border-left: var(--dokk-hairline-width) solid
      var(--dokk-semantic-outlineVariant);
  }

  .dokk-tool-call-tree__omission {
    cursor: pointer;
    min-height: var(--dokk-component-toolCallCard-row-height);
    font: var(--dokk-style-row);
    color: var(--dokk-semantic-onSurfaceTertiary);
    border-radius: var(--dokk-radius-sm);
  }

  .dokk-tool-call-tree__omission:focus-visible {
    outline: var(--dokk-borderWidth-focusRing) solid
      var(--dokk-semantic-focusRing);
    outline-offset: calc(-1 * var(--dokk-borderWidth-focusRing));
  }
</style>
