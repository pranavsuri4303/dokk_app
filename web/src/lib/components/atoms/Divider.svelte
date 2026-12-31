<script lang="ts">
  let {
    orientation = 'horizontal',
    spaced = true
  }: {
    orientation?: 'horizontal' | 'vertical';
    spaced?: boolean;
  } = $props();
</script>

{#if orientation === 'horizontal'}
  <hr
    class="dokk-divider dokk-divider--horizontal"
    data-spaced={spaced}
  />
{:else}
  <div
    class="dokk-divider dokk-divider--vertical"
    data-spaced={spaced}
  ></div>
{/if}

<style>
  .dokk-divider {
    border: none;
    margin: 0;
    flex-shrink: 0;
  }

  .dokk-divider--horizontal {
    width: 100%;
    height: var(--dokk-hairline-width);
    background: var(--dokk-semantic-surfaceContainerHigh);
  }

  .dokk-divider--horizontal[data-spaced='true'] {
    margin-block: var(--dokk-spacing-sm);
  }

  .dokk-divider--vertical {
    width: var(--dokk-hairline-width);
    align-self: stretch;
    background: var(--dokk-semantic-surfaceContainerHigh);
  }

  .dokk-divider--vertical[data-spaced='true'] {
    margin-inline: var(--dokk-spacing-sm);
  }
</style>
