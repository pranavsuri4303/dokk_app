<script lang="ts">
  let {
    children
  }: {
    children?: import('svelte').Snippet;
  } = $props();
</script>

<kbd class="dokk-kbd">
  {@render children?.()}
</kbd>

<style>
  .dokk-kbd {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: var(--dokk-controlSize-xs-height);
    height: var(--dokk-controlSize-xs-height);
    padding: 0 var(--dokk-spacing-xs);
    border-radius: var(--dokk-radius-sm);
    border: var(--dokk-borderWidth-thin) solid var(--dokk-semantic-surfaceContainerHigh);
    background: var(--dokk-semantic-surfaceContainerLow);
    color: var(--dokk-semantic-onSurfaceSecondary);
    font: var(--dokk-style-caption);
    font-family: var(--dokk-font-family-mono);
  }
</style>
