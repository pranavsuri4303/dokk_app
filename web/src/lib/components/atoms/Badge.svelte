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
    padding: 2px var(--dokk-spacing-sm);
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
    background: var(--dokk-color-success-100);
    color: var(--dokk-color-success-900);
  }
  .dokk-badge[data-variant='warning'] {
    background: var(--dokk-color-warning-100);
    color: var(--dokk-color-warning-900);
  }
  .dokk-badge[data-variant='danger'] {
    background: var(--dokk-color-danger-100);
    color: var(--dokk-color-danger-900);
  }
  .dokk-badge[data-variant='info'] {
    background: var(--dokk-color-info-100);
    color: var(--dokk-color-info-900);
  }

  @media (prefers-color-scheme: dark) {
    .dokk-badge[data-variant='success'] {
      background: var(--dokk-color-success-900);
      color: var(--dokk-color-success-100);
    }
    .dokk-badge[data-variant='warning'] {
      background: var(--dokk-color-warning-900);
      color: var(--dokk-color-warning-100);
    }
    .dokk-badge[data-variant='danger'] {
      background: var(--dokk-color-danger-900);
      color: var(--dokk-color-danger-100);
    }
    .dokk-badge[data-variant='info'] {
      background: var(--dokk-color-info-900);
      color: var(--dokk-color-info-100);
    }
  }
</style>