<script lang="ts">
  let {
    forId = '',
    children
  }: {
    forId?: string;
    children?: import('svelte').Snippet;
  } = $props();
</script>

<label class="dokk-label" for={forId || undefined}>
  {@render children?.()}
</label>

<style>
  .dokk-label {
    display: inline-flex;
    align-items: center;
    gap: var(--dokk-spacing-xs);
    font: var(--dokk-style-subhead);
    color: var(--dokk-semantic-onSurfaceSecondary);
  }
</style>
