<script lang="ts">
  let {
    elevation = 1,
    padded = true,
    children
  }: {
    elevation?: 1 | 2 | 3;
    padded?: boolean;
    children?: import('svelte').Snippet;
  } = $props();
</script>

<div
  class="dokk-card"
  data-elevation={elevation}
  data-padded={padded}
>
  {@render children?.()}
</div>

<style>
  .dokk-card {
    border-radius: var(--dokk-radius-lg);
    border: var(--dokk-borderWidth-thin) solid var(--dokk-comp-card-border);
    background: var(--dokk-comp-card-bg);
  }

  .dokk-card[data-elevation='1'] {
    box-shadow: var(--dokk-elevation-shadow-level1);
  }
  .dokk-card[data-elevation='2'] {
    box-shadow: var(--dokk-elevation-shadow-level2);
  }
  .dokk-card[data-elevation='3'] {
    box-shadow: var(--dokk-elevation-shadow-level3);
  }

  .dokk-card[data-padded='true'] {
    padding: var(--dokk-component-card-padding);
  }
</style>