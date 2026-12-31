<script lang="ts">
  import { Tooltip } from 'bits-ui';

  let {
    text = '',
    children
  }: {
    text?: string;
    children?: import('svelte').Snippet;
  } = $props();
</script>

<Tooltip.Provider delayDuration={200}>
  <Tooltip.Root>
    <Tooltip.Trigger>
      {#snippet child({ props })}
        <span class="dokk-tooltip__trigger" {...props}>
          {@render children?.()}
        </span>
      {/snippet}
    </Tooltip.Trigger>
    <Tooltip.Portal>
      <Tooltip.Content class="dokk-tooltip__content" sideOffset={6}>
        {text}
      </Tooltip.Content>
    </Tooltip.Portal>
  </Tooltip.Root>
</Tooltip.Provider>

<style>
  .dokk-tooltip__trigger {
    display: inline-flex;
  }

  :global(.dokk-tooltip__content) {
    z-index: var(--dokk-zIndex-tooltip);
    padding: var(--dokk-component-tooltip-padding-y)
      var(--dokk-component-tooltip-padding-x);
    border-radius: var(--dokk-radius-md);
    background: var(--dokk-comp-tooltip-bg);
    color: var(--dokk-comp-tooltip-fg);
    font: var(--dokk-style-caption);
    box-shadow: var(--dokk-elevation-shadow-level2);
  }
</style>
