<script lang="ts">
  import Icon from '../atoms/Icon.svelte';
  import IconButton from '../atoms/IconButton.svelte';
  import Spinner from '../atoms/Spinner.svelte';
  import SidebarItem from '../molecules/SidebarItem.svelte';
  import SearchField from '../molecules/SearchField.svelte';
  import { sidebar } from '$stores/sidebar.svelte';
  import { relativeTime } from '$lib/util/time';

  type ChatItem = {
    id: string;
    title: string;
    updatedAtSec?: number;
  };

  let {
    chats = [],
    activeChatId = '',
    onnewchat,
    onselectchat,
    onsearch,
    chatsLoading = false,
    chatsError = null,
    onretrychats,
    userName = '',
    onsignout,
    onsettings
  }: {
    chats?: ChatItem[];
    activeChatId?: string;
    onnewchat?: () => void;
    onselectchat?: (id: string) => void;
    onsearch?: (query: string) => void;
    chatsLoading?: boolean;
    chatsError?: string | null;
    onretrychats?: () => void;
    userName?: string;
    onsignout?: () => void;
    onsettings?: () => void;
  } = $props();

  let searchValue = $state('');

  function handleSearchInput(event: Event) {
    const target = event.currentTarget as HTMLInputElement | null;
    onsearch?.(target?.value ?? searchValue);
  }
</script>

<aside
  class="dokk-sidebar"
  data-expanded={sidebar.expanded}
  data-mobile-open={sidebar.mobileOpen}
  aria-label="Sidebar"
>
  <nav class="dokk-sidebar__inner">
    <header class="dokk-sidebar__header">
      <span class="dokk-sidebar__brand">
        <span class="dokk-sidebar__brandmark" aria-hidden="true">
          <Icon name="chat" size="sm" />
        </span>
        {#if sidebar.expanded}
          <span class="dokk-sidebar__brandname">Dokk</span>
        {/if}
      </span>
      <IconButton
        icon={sidebar.expanded ? 'panelLeft' : 'panelRight'}
        label={sidebar.expanded ? 'Collapse sidebar' : 'Expand sidebar'}
        variant="ghost"
        size="sm"
        pressed={!sidebar.expanded}
        onclick={() => sidebar.toggle()}
      />
    </header>

    {#if sidebar.expanded}
      <div class="dokk-sidebar__actions">
        <button
          type="button"
          class="dokk-sidebar__new-chat"
          onclick={onnewchat}
        >
          <span class="dokk-sidebar__new-chat-icon" aria-hidden="true">
            <Icon name="plus" size="sm" />
          </span>
          <span>New chat</span>
        </button>

        <div class="dokk-sidebar__search">
          <SearchField
            bind:value={searchValue}
            ariaLabel="Search chats"
            oninput={handleSearchInput}
          />
        </div>
      </div>
    {:else}
      <div class="dokk-sidebar__rail-actions">
        <IconButton
          icon="plus"
          label="New chat"
          variant="ghost"
          size="sm"
          onclick={onnewchat}
        />
      </div>
    {/if}

    <section class="dokk-sidebar__chats" aria-label="Chats">
      {#if sidebar.expanded}
        <h2 class="dokk-sidebar__section-title">Chats</h2>
      {/if}

      {#if chatsLoading && chats.length === 0}
        <div class="dokk-sidebar__empty" role="status">
          <Spinner size="sm" />
          <span class="dokk-sidebar__empty-text">Loading chats…</span>
        </div>
      {:else if chatsError && chats.length === 0}
        <div
          class="dokk-sidebar__empty dokk-sidebar__empty--error"
          role="alert"
        >
          <span class="dokk-sidebar__empty-text">Couldn’t load chats</span>
          {#if onretrychats}
            <button
              type="button"
              class="dokk-sidebar__retry"
              onclick={onretrychats}
            >
              Retry
            </button>
          {/if}
        </div>
      {:else if chats.length === 0 && sidebar.expanded}
        <div class="dokk-sidebar__empty">
          <span class="dokk-sidebar__empty-text">No chats yet</span>
        </div>
      {:else}
        {#each chats as chat (chat.id)}
          <SidebarItem
            label={chat.title}
            icon={sidebar.expanded ? undefined : 'chat'}
            meta={sidebar.expanded && chat.updatedAtSec
              ? relativeTime(chat.updatedAtSec)
              : ''}
            active={chat.id === activeChatId}
            muted={!sidebar.expanded}
            onclick={() => onselectchat?.(chat.id)}
          />
        {/each}
      {/if}
    </section>

    <section class="dokk-sidebar__footer">
      <SidebarItem
        label="Providers"
        icon="settings"
        muted={!sidebar.expanded}
        onclick={() => onsettings?.()}
      />
      <SidebarItem
        label={userName || 'User'}
        icon="user"
        muted={!sidebar.expanded}
      />
      {#if onsignout}
        <SidebarItem
          label="Sign out"
          icon="logOut"
          muted={!sidebar.expanded}
          onclick={() => onsignout?.()}
        />
      {/if}
    </section>
  </nav>
</aside>

{#if sidebar.mobileOpen}
  <button
    class="dokk-sidebar__overlay"
    onclick={() => sidebar.closeMobile()}
    aria-label="Close sidebar"
  ></button>
{/if}

<style>
  .dokk-sidebar {
    --dokk-comp-sidebar-item-fg: var(--dokk-semantic-onSurface);
    --dokk-comp-sidebar-item-fg-muted: var(--dokk-semantic-onSurfaceSecondary);
    --dokk-comp-sidebar-item-hover-bg: color-mix(
      in srgb,
      var(--dokk-semantic-onSurface) 6%,
      transparent
    );
    --dokk-comp-sidebar-item-active-bg: color-mix(
      in srgb,
      var(--dokk-semantic-onSurface) 12%,
      transparent
    );
    --dokk-component-sidebarItem-height: 32px;
    --dokk-component-sidebarItem-padding-x: 10px;

    position: relative;
    display: flex;
    flex-direction: column;
    height: 100vh;
    width: var(--dokk-layout-sidebar-defaultWidth);
    min-width: var(--dokk-layout-sidebar-minWidth);
    max-width: var(--dokk-layout-sidebar-maxWidth);
    background: var(--dokk-semantic-surface);
    border-right: var(--dokk-borderWidth-thin) solid
      var(--dokk-semantic-surfaceContainerHigh);
    transition: width var(--dokk-motion-duration-medium)
      cubic-bezier(0.22, 1, 0.36, 1);
    overflow: hidden;
    z-index: var(--dokk-zIndex-sticky);
  }

  .dokk-sidebar[data-expanded='false'] {
    width: 48px;
    min-width: 48px;
    max-width: 48px;
    --dokk-component-sidebarItem-height: 32px;
  }

  .dokk-sidebar__inner {
    display: flex;
    flex-direction: column;
    height: 100%;
    width: 100%;
    min-width: 0;
  }

  .dokk-sidebar__header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dokk-spacing-sm);
    padding: var(--dokk-spacing-md) var(--dokk-spacing-sm) var(--dokk-spacing-sm)
      var(--dokk-spacing-md);
  }

  .dokk-sidebar__brand {
    display: inline-flex;
    align-items: center;
    gap: var(--dokk-spacing-sm);
    min-width: 0;
    color: var(--dokk-semantic-onSurface);
  }

  .dokk-sidebar__brandmark {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    border-radius: var(--dokk-radius-md);
    background: var(--dokk-semantic-surfaceContainerHigh);
    color: var(--dokk-semantic-onSurface);
    flex-shrink: 0;
  }

  .dokk-sidebar__brandname {
    font: var(--dokk-style-bodyStrong);
    color: var(--dokk-semantic-onSurface);
  }

  .dokk-sidebar[data-expanded='false'] .dokk-sidebar__header {
    flex-direction: column;
    justify-content: center;
    align-items: center;
    gap: var(--dokk-spacing-xs);
    padding: var(--dokk-spacing-sm) 0;
  }

  .dokk-sidebar__actions {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-sm);
    padding: 0 var(--dokk-spacing-md) var(--dokk-spacing-sm);
  }

  .dokk-sidebar__new-chat {
    display: flex;
    align-items: center;
    gap: var(--dokk-spacing-sm);
    width: 100%;
    height: var(--dokk-controlSize-lg-height);
    padding: 0 var(--dokk-spacing-sm);
    border: none;
    border-radius: var(--dokk-radius-md);
    background: transparent;
    color: var(--dokk-semantic-onSurface);
    font: var(--dokk-style-body);
    text-align: left;
    cursor: pointer;
    transition: background-color var(--dokk-motion-duration-short)
      var(--dokk-motion-easing-standard);
  }

  .dokk-sidebar__new-chat:hover {
    background: var(--dokk-semantic-surfaceContainerHigh);
  }

  .dokk-sidebar__new-chat:focus-visible {
    outline: 2px solid var(--dokk-semantic-focusRing);
    outline-offset: -2px;
  }

  .dokk-sidebar__new-chat-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--dokk-semantic-onSurfaceSecondary);
  }

  .dokk-sidebar__search {
    padding: 0;
  }

  .dokk-sidebar__search :global(div.dokk-input-wrap) {
    height: var(--dokk-controlSize-lg-height);
    padding-left: calc(
      var(--dokk-spacing-sm) + var(--dokk-iconSize-sm) + var(--dokk-spacing-sm)
    );
    border-color: transparent;
    background: var(--dokk-semantic-surfaceContainerLow);
  }

  .dokk-sidebar__search :global(div.dokk-input-wrap:focus-within) {
    border-color: var(--dokk-semantic-focusRing);
    box-shadow: none;
  }

  .dokk-sidebar__search :global(.dokk-input::placeholder) {
    color: var(--dokk-semantic-onSurfaceMuted);
  }

  .dokk-sidebar__search :global(.dokk-search > .dokk-icon) {
    left: var(--dokk-spacing-sm);
    color: var(--dokk-semantic-onSurfaceMuted);
  }

  .dokk-sidebar__rail-actions {
    display: flex;
    justify-content: center;
    padding: var(--dokk-spacing-xs) 0;
  }

  .dokk-sidebar__chats {
    flex: 1;
    overflow-y: auto;
    overflow-x: hidden;
    padding: var(--dokk-spacing-xs) var(--dokk-spacing-sm) var(--dokk-spacing-sm);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .dokk-sidebar :global(.dokk-sidebar-item) {
    gap: var(--dokk-spacing-sm);
  }

  .dokk-sidebar__chats :global(.dokk-sidebar-item:not([data-active='true'])) {
    color: var(--dokk-semantic-onSurfaceSecondary);
  }

  .dokk-sidebar__chats
    :global(.dokk-sidebar-item:hover:not([data-active='true'])) {
    color: var(--dokk-semantic-onSurface);
  }

  .dokk-sidebar__section-title {
    margin: var(--dokk-spacing-xs) var(--dokk-spacing-sm) var(--dokk-spacing-xs);
    font: var(--dokk-style-caption);
    font-weight: var(--dokk-font-weight-semibold);
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--dokk-semantic-onSurfaceMuted);
  }

  .dokk-sidebar__empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--dokk-spacing-sm);
    padding: var(--dokk-spacing-xl) var(--dokk-spacing-md);
  }

  .dokk-sidebar__empty-text {
    font: var(--dokk-style-body);
    color: var(--dokk-semantic-onSurfaceMuted);
    text-align: center;
  }

  .dokk-sidebar__empty--error .dokk-sidebar__empty-text {
    color: var(--dokk-semantic-onSurface);
  }

  .dokk-sidebar__retry {
    border: none;
    background: transparent;
    color: var(--dokk-semantic-onSurface);
    font: var(--dokk-style-bodyStrong);
    cursor: pointer;
    padding: var(--dokk-spacing-xs) var(--dokk-spacing-sm);
    border-radius: var(--dokk-radius-md);
  }

  .dokk-sidebar__retry:hover {
    background: var(--dokk-semantic-surfaceContainerHigh);
  }

  .dokk-sidebar__footer {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: var(--dokk-spacing-sm);
    border-top: var(--dokk-borderWidth-thin) solid
      var(--dokk-semantic-surfaceContainerHigh);
  }

  .dokk-sidebar[data-expanded='false'] .dokk-sidebar__chats,
  .dokk-sidebar[data-expanded='false'] .dokk-sidebar__footer {
    align-items: center;
    padding-left: 0;
    padding-right: 0;
  }

  .dokk-sidebar[data-expanded='false'] :global(.dokk-sidebar-item) {
    justify-content: center;
    gap: 0;
    width: 32px;
    padding: 0;
  }

  .dokk-sidebar[data-expanded='false'] :global(.dokk-sidebar-item__label),
  .dokk-sidebar[data-expanded='false'] :global(.dokk-sidebar-item__badge),
  .dokk-sidebar[data-expanded='false'] :global(.dokk-sidebar-item__meta) {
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

  .dokk-sidebar__overlay {
    display: none;
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.5);
    z-index: calc(var(--dokk-zIndex-sticky) - 1);
    border: none;
    cursor: pointer;
  }

  @media (max-width: 768px) {
    .dokk-sidebar {
      position: fixed;
      left: 0;
      top: 0;
      z-index: var(--dokk-zIndex-overlay);
      transform: translateX(-100%);
      transition: transform var(--dokk-motion-duration-medium)
        cubic-bezier(0.22, 1, 0.36, 1);
      box-shadow: var(--dokk-elevation-shadow-level3);
    }

    .dokk-sidebar[data-mobile-open='true'] {
      transform: translateX(0);
    }

    .dokk-sidebar[data-expanded='false'] {
      width: var(--dokk-layout-sidebar-defaultWidth);
      min-width: var(--dokk-layout-sidebar-minWidth);
      max-width: var(--dokk-layout-sidebar-maxWidth);
    }

    .dokk-sidebar__overlay {
      display: block;
    }
  }
</style>
