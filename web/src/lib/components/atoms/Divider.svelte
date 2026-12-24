<script lang="ts">
  let { orientation = 'horizontal' }: {
    orientation?: 'horizontal' | 'vertical';
  } = $props();
</script>

{#if orientation === 'horizontal'}
  <hr class="dokk-divider dokk-divider--horizontal" />
{:else}
  <div class="dokk-divider dokk-divider--vertical"></div>
{/if}

<style>
  .dokk-divider {
    border: none;
    margin: 0;
    flex-shrink: 0;
  }

  .dokk-divider--horizontal {
    width: 100%;
    height: var(--dokk-borderWidth-thin);
    background: var(--dokk-semantic-surfaceContainerHigh);
  }

  .dokk-divider--vertical {
    width: var(--dokk-borderWidth-thin);
    align-self: stretch;
    background: var(--dokk-semantic-surfaceContainerHigh);
  }
</style>