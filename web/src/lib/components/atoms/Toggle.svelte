<script lang="ts">
  import { Toggle } from 'bits-ui';

  let {
    pressed = $bindable(false),
    disabled = false,
    children
  }: {
    pressed?: boolean;
    disabled?: boolean;
    children?: import('svelte').Snippet;
  } = $props();
</script>

<Toggle.Root class="dokk-toggle" bind:pressed {disabled}>
  {@render children?.()}
</Toggle.Root>

<style>
  :global(.dokk-toggle) {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    height: var(--dokk-controlSize-sm-height);
    padding: 0 var(--dokk-controlSize-sm-padding-x);
    border-radius: var(--dokk-radius-md);
    border: var(--dokk-hairline-width) solid
      var(--dokk-comp-button-secondary-border);
    background: var(--dokk-comp-button-secondary-bg);
    color: var(--dokk-comp-button-secondary-fg);
    font: var(--dokk-style-small);
    cursor: pointer;
  }

  :global(.dokk-toggle[data-state='on']) {
    background: var(--dokk-comp-sidebar-item-active-bg);
    border-color: var(--dokk-semantic-accent);
  }

  :global(.dokk-toggle:disabled) {
    opacity: var(--dokk-opacity-disabled);
    cursor: not-allowed;
  }

  :global(.dokk-toggle:focus-visible) {
    outline: var(--dokk-borderWidth-focusRing) solid var(--dokk-semantic-focusRing);
    outline-offset: var(--dokk-spacing-xxxs);
  }
</style>
