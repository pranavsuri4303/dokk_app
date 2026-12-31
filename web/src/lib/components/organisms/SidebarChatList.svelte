<script lang="ts">
  import Skeleton from '../atoms/Skeleton.svelte';
  import SidebarItem from '../molecules/SidebarItem.svelte';
  import { relativeTime } from '$lib/util/time';

  type ChatItem = {
    id: string;
    title: string;
    updatedAtSec?: number;
  };

  let {
    chats = [],
    activeChatId = '',
    collapsed = false,
    loading = false,
    error = null,
    onselectchat,
    onretry,
  }: {
    chats?: ChatItem[];
    activeChatId?: string;
    collapsed?: boolean;
    loading?: boolean;
    error?: string | null;
    onselectchat?: (id: string) => void;
    onretry?: () => void;
  } = $props();

  const skeletonRows = [0, 1, 2, 3, 4, 5];
</script>

<section
  class="dokk-sidebar-chats"
  data-collapsed={collapsed}
  aria-label="Chats"
>
  {#if !collapsed}
    <h2 class="dokk-sidebar-chats__title">Chats</h2>
  {/if}

  {#if loading && chats.length === 0}
    <div
      class="dokk-sidebar-chats__skeleton"
      role="status"
      aria-label="Loading chats"
    >
      {#each skeletonRows as row (row)}
        <Skeleton
          width={collapsed
            ? 'var(--dokk-component-sidebar-rail-control)'
            : row % 2 === 0
              ? '92%'
              : '74%'}
          height="var(--dokk-component-sidebar-row-height)"
        />
      {/each}
    </div>
  {:else if error && chats.length === 0}
    <div
      class="dokk-sidebar-chats__empty dokk-sidebar-chats__empty--error"
      role="alert"
    >
      <span class="dokk-sidebar-chats__empty-text">Couldn’t load chats</span>
      {#if onretry}
        <button
          type="button"
          class="dokk-sidebar-chats__retry"
          onclick={onretry}
        >
          Retry
        </button>
      {/if}
    </div>
  {:else if chats.length === 0 && !collapsed}
    <div class="dokk-sidebar-chats__empty">
      <span class="dokk-sidebar-chats__empty-text">No chats yet</span>
    </div>
  {:else}
    {#each chats as chat (chat.id)}
      <SidebarItem
        label={chat.title}
        icon={collapsed ? 'chat' : undefined}
        meta={!collapsed && chat.updatedAtSec
          ? relativeTime(chat.updatedAtSec)
          : ''}
        active={chat.id === activeChatId}
        muted={collapsed}
        onclick={() => onselectchat?.(chat.id)}
      />
    {/each}
  {/if}
</section>

<style>
  .dokk-sidebar-chats {
    flex: 1;
    overflow-y: auto;
    overflow-x: hidden;
    padding: var(--dokk-spacing-xs) 0 var(--dokk-spacing-sm);
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-xxxs);
  }

  .dokk-sidebar-chats[data-collapsed='true'] {
    align-items: center;
    padding-left: 0;
    padding-right: 0;
    gap: var(--dokk-spacing-md);
  }

  .dokk-sidebar-chats :global(.dokk-sidebar-item:not([data-active='true'])) {
    color: var(--dokk-semantic-onSurfaceSecondary);
  }

  .dokk-sidebar-chats
    :global(.dokk-sidebar-item:hover:not([data-active='true'])) {
    color: var(--dokk-semantic-onSurface);
  }

  .dokk-sidebar-chats[data-collapsed='true'] :global(.dokk-sidebar-item) {
    justify-content: center;
    gap: 0;
    width: var(--dokk-component-sidebar-rail-control);
    height: var(--dokk-component-sidebar-rail-control);
    padding: 0;
  }

  .dokk-sidebar-chats[data-collapsed='true'] :global(.dokk-sidebar-item__label),
  .dokk-sidebar-chats[data-collapsed='true'] :global(.dokk-sidebar-item__badge),
  .dokk-sidebar-chats[data-collapsed='true'] :global(.dokk-sidebar-item__meta) {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: -1px;
    padding: 0;
    overflow: hidden;
    clip: rect(0 0 0 0);
    white-space: nowrap;
    border: 0;
  }

  .dokk-sidebar-chats__title {
    margin: var(--dokk-spacing-xs) var(--dokk-component-sidebar-row-pad)
      var(--dokk-spacing-xs);
    font: var(--dokk-style-caption);
    font-weight: var(--dokk-font-weight-semibold);
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--dokk-semantic-onSurfaceMuted);
  }

  .dokk-sidebar-chats__skeleton {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-xxxs);
    padding: var(--dokk-spacing-xs) 0;
  }

  .dokk-sidebar-chats__empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--dokk-spacing-sm);
    padding: var(--dokk-spacing-xl) var(--dokk-spacing-md);
  }

  .dokk-sidebar-chats__empty-text {
    font: var(--dokk-style-body);
    color: var(--dokk-semantic-onSurfaceMuted);
    text-align: center;
  }

  .dokk-sidebar-chats__empty--error .dokk-sidebar-chats__empty-text {
    color: var(--dokk-semantic-onSurface);
  }

  .dokk-sidebar-chats__retry {
    border: none;
    background: transparent;
    color: var(--dokk-semantic-onSurface);
    font: var(--dokk-style-bodyStrong);
    cursor: pointer;
    padding: var(--dokk-spacing-xs) var(--dokk-spacing-sm);
    border-radius: var(--dokk-radius-md);
  }

  .dokk-sidebar-chats__retry:hover {
    background: var(--dokk-semantic-surfaceContainerHigh);
  }

  .dokk-sidebar-chats__retry:focus-visible {
    outline: var(--dokk-borderWidth-focusRing) solid
      var(--dokk-semantic-focusRing);
    outline-offset: calc(var(--dokk-borderWidth-focusRing) * -1);
  }
</style>
