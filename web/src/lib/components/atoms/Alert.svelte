<script lang="ts">
  import Icon from './Icon.svelte';
  import type { DokkIconName } from '$lib/icons/catalog';

  let {
    variant = 'info',
    title = '',
    children
  }: {
    variant?: 'info' | 'success' | 'warning' | 'danger';
    title?: string;
    children?: import('svelte').Snippet;
  } = $props();

  const icon = $derived<DokkIconName>(
    variant === 'success'
      ? 'circleCheck'
      : variant === 'danger' || variant === 'warning'
       ? 'alert'
       : 'info'
  );
</script>

<div class="dokk-alert" data-variant={variant} role="status">
  <Icon name={icon} size="sm" />
  <div class="dokk-alert__body">
    {#if title}
      <strong class="dokk-alert__title">{title}</strong>
    {/if}
    <div class="dokk-alert__content">
      {@render children?.()}
    </div>
  </div>
</div>

<style>
  .dokk-alert {
    display: flex;
    align-items: flex-start;
    gap: var(--dokk-spacing-sm);
    padding: var(--dokk-spacing-md);
    border-radius: var(--dokk-radius-md);
    border: var(--dokk-borderWidth-thin) solid var(--dokk-semantic-surfaceContainerHigh);
    background: var(--dokk-semantic-surface);
    color: var(--dokk-semantic-onSurface);
    font: var(--dokk-style-body);
  }

  .dokk-alert[data-variant='success'] {
    border-color: var(--dokk-color-success-600);
  }

  .dokk-alert[data-variant='warning'] {
    border-color: var(--dokk-color-warning-600);
  }

  .dokk-alert[data-variant='danger'] {
    border-color: var(--dokk-color-danger-600);
  }

  .dokk-alert__title {
    display: block;
    font: var(--dokk-style-bodyStrong);
    margin-bottom: var(--dokk-spacing-xs);
  }

  .dokk-alert__content {
    color: var(--dokk-semantic-onSurfaceSecondary);
  }
</style>
