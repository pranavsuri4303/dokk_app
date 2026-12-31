<script lang="ts">
  let {
    variant = 'default',
    children
  }: {
    variant?: 'default' | 'success' | 'warning' | 'danger' | 'info';
    children?: import('svelte').Snippet;
  } = $props();
</script>

<span class="dokk-badge" data-variant={variant}>
  {@render children?.()}
</span>

<style>
  .dokk-badge {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: var(--dokk-component-badge-padding-y)
      var(--dokk-component-badge-padding-x);
    border-radius: var(--dokk-radius-pill);
    font-size: var(--dokk-font-size-caption);
    font-weight: var(--dokk-font-weight-medium);
    line-height: var(--dokk-lineHeight-caption);
    white-space: nowrap;
    user-select: none;
  }

  .dokk-badge[data-variant='default'] {
    background: var(--dokk-semantic-surfaceContainerHigh);
    color: var(--dokk-semantic-onSurface);
  }
  .dokk-badge[data-variant='success'] {
    background: var(--dokk-semantic-statusSuccess);
    color: var(--dokk-semantic-onStatusSuccess);
  }
  .dokk-badge[data-variant='warning'] {
    background: var(--dokk-semantic-statusWarn);
    color: var(--dokk-semantic-onStatusWarn);
  }
  .dokk-badge[data-variant='danger'] {
    background: var(--dokk-semantic-statusDanger);
    color: var(--dokk-semantic-onStatusDanger);
  }
  .dokk-badge[data-variant='info'] {
    background: var(--dokk-semantic-statusInfo);
    color: var(--dokk-semantic-onStatusInfo);
  }
</style>