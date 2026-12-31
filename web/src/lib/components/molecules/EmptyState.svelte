<script lang="ts">
  import Icon from '../atoms/Icon.svelte';
  import Button from '../atoms/Button.svelte';
  import type { DokkIconName } from '$lib/icons/catalog';

  let {
    icon = 'info',
    title = '',
    description = '',
    actionLabel = '',
    onaction
  }: {
    icon?: DokkIconName;
    title?: string;
    description?: string;
    actionLabel?: string;
    onaction?: () => void;
  } = $props();
</script>

<div class="dokk-empty-state">
  <div class="dokk-empty-state__icon">
    <Icon name={icon} size="display" />
  </div>
  {#if title}
    <h3 class="dokk-empty-state__title">{title}</h3>
  {/if}
  {#if description}
    <p class="dokk-empty-state__desc">{description}</p>
  {/if}
  {#if actionLabel && onaction}
    <Button variant="primary" onclick={onaction}>{actionLabel}</Button>
  {/if}
</div>

<style>
  .dokk-empty-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--dokk-spacing-md);
    padding: 0 var(--dokk-spacing-xl);
    text-align: center;
  }

  .dokk-empty-state__icon {
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--dokk-semantic-onSurfaceMuted);
    width: var(--dokk-component-emptyState-icon-size);
    height: var(--dokk-component-emptyState-icon-size);
  }

  .dokk-empty-state__icon :global(.dokk-icon) {
    width: var(--dokk-component-emptyState-icon-size);
    height: var(--dokk-component-emptyState-icon-size);
  }

  .dokk-empty-state__title {
    margin: 0;
    font: var(--dokk-style-headline);
    color: var(--dokk-semantic-onSurface);
  }

  .dokk-empty-state__desc {
    margin: 0;
    font: var(--dokk-style-body);
    line-height: var(--dokk-lineHeight-bodyRelaxed);
    color: var(--dokk-semantic-onSurfaceMuted);
    max-width: var(--dokk-layout-content-minWidth);
  }
</style>
