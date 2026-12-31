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
    min-width: var(--dokk-iconSize-sm);
    height: var(--dokk-iconSize-sm);
    padding: 0 var(--dokk-spacing-xxxs);
    border-radius: var(--dokk-radius-sm);
    border: none;
    background: var(--dokk-semantic-surfaceContainerLow);
    color: var(--dokk-semantic-onSurfaceSecondary);
    font: var(--dokk-style-caption);
    font-family: var(--dokk-font-family-mono);
    line-height: var(--dokk-lineHeight-caption);
  }
</style>
