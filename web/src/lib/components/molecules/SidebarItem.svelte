<script lang="ts">
  import Icon from '../atoms/Icon.svelte';
  import type { DokkIconName } from '$lib/icons/catalog';

  let {
    label,
    icon,
    active = false,
    muted = false,
    href = '',
    badge = '',
    meta = '',
    onclick
  }: {
    label: string;
    icon?: DokkIconName;
    active?: boolean;
    muted?: boolean;
    href?: string;
    badge?: string;
    meta?: string;
    onclick?: (e: MouseEvent) => void;
  } = $props();
</script>

{#if href}
  <a
    class="dokk-sidebar-item"
    data-active={active}
    data-muted={muted}
    {href}
    {onclick}
    title={label}
    aria-current={active ? 'page' : undefined}
    aria-label={label}
  >
    {#if icon}
      <span class="dokk-sidebar-item__icon" aria-hidden="true">
        <Icon name={icon} size="sm" />
      </span>
    {/if}
    <span class="dokk-sidebar-item__label">{label}</span>
    {#if meta}
      <span class="dokk-sidebar-item__meta">{meta}</span>
    {/if}
    {#if badge}
      <span class="dokk-sidebar-item__badge">{badge}</span>
    {/if}
  </a>
{:else}
  <button
    type="button"
    class="dokk-sidebar-item"
    data-active={active}
    data-muted={muted}
    aria-current={active ? 'page' : undefined}
    aria-label={label}
    {onclick}
    title={label}
  >
    {#if icon}
      <span class="dokk-sidebar-item__icon" aria-hidden="true">
        <Icon name={icon} size="sm" />
      </span>
    {/if}
    <span class="dokk-sidebar-item__label">{label}</span>
    {#if meta}
      <span class="dokk-sidebar-item__meta">{meta}</span>
    {/if}
    {#if badge}
      <span class="dokk-sidebar-item__badge">{badge}</span>
    {/if}
  </button>
{/if}

<style>
  .dokk-sidebar-item {
    display: flex;
    align-items: center;
    gap: var(--dokk-spacing-md);
    width: 100%;
    height: var(--dokk-component-sidebarItem-height);
    padding: 0 var(--dokk-component-sidebarItem-padding-x);
    border-radius: var(--dokk-radius-md);
    border: none;
    background: transparent;
    color: var(--dokk-comp-sidebar-item-fg);
    font: var(--dokk-style-body);
    text-decoration: none;
    cursor: pointer;
    transition:
      background-color var(--dokk-motion-duration-short) var(--dokk-motion-easing-standard),
      color var(--dokk-motion-duration-short) var(--dokk-motion-easing-standard);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    text-align: left;
  }

  .dokk-sidebar-item:hover:not([data-active='true']) {
    background: var(--dokk-comp-sidebar-item-hover-bg);
  }

  .dokk-sidebar-item[data-active='true'] {
    background: var(--dokk-comp-sidebar-item-active-bg);
    font-weight: var(--dokk-font-weight-semibold);
  }

  .dokk-sidebar-item[data-muted='true'] {
    color: var(--dokk-comp-sidebar-item-fg-muted);
  }

  .dokk-sidebar-item__icon {
    display: flex;
    align-items: center;
    justify-content: center;
    width: var(--dokk-iconSize-md);
    height: var(--dokk-iconSize-md);
    flex-shrink: 0;
  }

  .dokk-sidebar-item__label {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    min-width: 0;
  }

  .dokk-sidebar-item__badge {
    flex-shrink: 0;
    font-size: var(--dokk-font-size-caption);
    color: var(--dokk-comp-sidebar-item-fg-muted);
    background: var(--dokk-semantic-surfaceContainerHigh);
    padding: 1px 6px;
    border-radius: var(--dokk-radius-pill);
  }

  .dokk-sidebar-item__meta {
    flex-shrink: 0;
    font: var(--dokk-style-caption);
    color: var(--dokk-comp-sidebar-item-fg-muted);
  }
</style>
