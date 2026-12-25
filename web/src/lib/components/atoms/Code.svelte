<script lang="ts">
  let {
    children
  }: {
    children?: import('svelte').Snippet;
  } = $props();
</script>

<code class="dokk-code">
  {@render children?.()}
</code>

<style>
  .dokk-code {
    display: inline-flex;
    align-items: center;
    padding: 0 var(--dokk-spacing-xs);
    border-radius: var(--dokk-radius-sm);
    background: var(--dokk-semantic-surfaceContainerHigh);
    color: var(--dokk-semantic-onSurface);
    font: var(--dokk-style-code);
  }
</style>
