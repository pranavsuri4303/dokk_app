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
  <Icon
    name={icon}
    size="sm"
    tone={variant === 'info'
      ? 'default'
      : variant === 'success'
        ? 'success'
        : variant === 'warning'
          ? 'warning'
          : 'danger'}
  />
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
    padding: var(--dokk-spacing-snug) var(--dokk-spacing-md);
    border-radius: var(--dokk-radius-lg);
    border: var(--dokk-hairline-width) solid transparent;
    font: var(--dokk-style-small);
  }

  .dokk-alert[data-variant='info'] {
    background: var(--dokk-semantic-statusInfo);
    color: var(--dokk-semantic-onStatusInfo);
    border-color: color-mix(
      in srgb,
      var(--dokk-semantic-onStatusInfo) 24%,
      transparent
    );
  }

  .dokk-alert[data-variant='success'] {
    background: var(--dokk-semantic-statusSuccess);
    color: var(--dokk-semantic-onStatusSuccess);
    border-color: color-mix(
      in srgb,
      var(--dokk-semantic-onStatusSuccess) 24%,
      transparent
    );
  }

  .dokk-alert[data-variant='warning'] {
    background: var(--dokk-semantic-statusWarn);
    color: var(--dokk-semantic-onStatusWarn);
    border-color: color-mix(
      in srgb,
      var(--dokk-semantic-onStatusWarn) 24%,
      transparent
    );
  }

  .dokk-alert[data-variant='danger'] {
    background: var(--dokk-semantic-statusDanger);
    color: var(--dokk-semantic-onStatusDanger);
    border-color: color-mix(
      in srgb,
      var(--dokk-semantic-onStatusDanger) 24%,
      transparent
    );
  }

  .dokk-alert__title {
    display: block;
    font: var(--dokk-style-bodyStrong);
    margin-bottom: var(--dokk-spacing-xs);
    color: inherit;
  }

  .dokk-alert__content {
    color: color-mix(in srgb, currentColor 82%, transparent);
  }
</style>
