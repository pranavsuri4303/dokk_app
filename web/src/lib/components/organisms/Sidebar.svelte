<script lang="ts">
  import Button from '../atoms/Button.svelte';
  import Icon from '../atoms/Icon.svelte';
  import Divider from '../atoms/Divider.svelte';
  import Spinner from '../atoms/Spinner.svelte';
  import SidebarItem from '../molecules/SidebarItem.svelte';
  import SearchField from '../molecules/SearchField.svelte';
  import { sidebar } from '$stores/sidebar.svelte';

  type ChatItem = {
    id: string;
    title: string;
    updatedAt?: string;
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
    onsignout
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
    <section class="dokk-sidebar__top">
      <button
        class="dokk-sidebar__toggle"
        onclick={() => sidebar.toggle()}
        aria-label={sidebar.expanded ? 'Collapse sidebar' : 'Expand sidebar'}
      >
        <Icon name={sidebar.expanded ? 'chevronLeft' : 'chevronRight'} size="md" />
      </button>

      {#if sidebar.expanded}
        <div class="dokk-sidebar__new-chat">
          <Button variant="primary" fullWidth onclick={onnewchat}>
            <Icon name="plus" size="sm" />
            New Chat
          </Button>
        </div>

        <div class="dokk-sidebar__search">
          <SearchField
            bind:value={searchValue}
            ariaLabel="Search chats"
            oninput={handleSearchInput}
          />
        </div>
      {/if}
    </section>

    <Divider />

    <section class="dokk-sidebar__chats" aria-label="Chats">
      {#if chatsLoading && chats.length === 0}
        <div class="dokk-sidebar__empty" role="status">
          <Spinner size="sm" />
          <span class="dokk-sidebar__empty-text">Loading chats…</span>
        </div>
      {:else if chatsError && chats.length === 0}
        <div class="dokk-sidebar__empty dokk-sidebar__empty--error" role="alert">
          <span class="dokk-sidebar__empty-text">Couldn’t load chats</span>
          {#if onretrychats}
            <Button variant="ghost" size="sm" onclick={onretrychats}>Retry</Button>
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
            icon="chat"
            active={chat.id === activeChatId}
            muted={!sidebar.expanded}
            onclick={() => onselectchat?.(chat.id)}
          />
        {/each}
      {/if}
    </section>

    <div class="dokk-sidebar__spacer"></div>

    <Divider />

    <section class="dokk-sidebar__footer">
      <SidebarItem label="Settings" icon="settings" muted={!sidebar.expanded} />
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
    position: relative;
    display: flex;
    flex-direction: column;
    height: 100vh;
    width: var(--dokk-layout-sidebar-defaultWidth);
    min-width: var(--dokk-layout-sidebar-minWidth);
    max-width: var(--dokk-layout-sidebar-maxWidth);
    background: var(--dokk-semantic-surface);
    border-right: var(--dokk-borderWidth-thin) solid var(--dokk-semantic-surfaceContainerHigh);
    transition: width var(--dokk-motion-duration-medium) cubic-bezier(0.22, 1, 0.36, 1);
    overflow: hidden;
    z-index: var(--dokk-zIndex-sticky);
  }

  .dokk-sidebar[data-expanded='false'] {
    width: 56px;
    min-width: 56px;
    max-width: 56px;
  }

  .dokk-sidebar__inner {
    display: flex;
    flex-direction: column;
    height: 100%;
    width: var(--dokk-layout-sidebar-defaultWidth);
    min-width: var(--dokk-layout-sidebar-minWidth);
  }

  .dokk-sidebar__top {
    display: flex;
    flex-direction: column;
    padding: var(--dokk-spacing-md);
    gap: var(--dokk-spacing-sm);
  }

  .dokk-sidebar__toggle {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    border-radius: var(--dokk-radius-md);
    border: none;
    background: transparent;
    color: var(--dokk-comp-sidebar-item-fg);
    cursor: pointer;
    align-self: flex-end;
    transition: background-color var(--dokk-motion-duration-short) var(--dokk-motion-easing-standard);
  }

  .dokk-sidebar__toggle:hover {
    background: var(--dokk-comp-sidebar-item-hover-bg);
  }

  .dokk-sidebar[data-expanded='false'] .dokk-sidebar__toggle {
    align-self: center;
  }

  .dokk-sidebar__new-chat {
    padding: 0;
  }

  .dokk-sidebar__search {
    padding: 0;
  }

  .dokk-sidebar__chats {
    flex: 1;
    overflow-y: auto;
    overflow-x: hidden;
    padding: var(--dokk-spacing-sm);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .dokk-sidebar__empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--dokk-spacing-sm);
    padding: var(--dokk-spacing-xl);
  }

  .dokk-sidebar__empty--error .dokk-sidebar__empty-text {
    color: var(--dokk-semantic-onSurface);
  }

  .dokk-sidebar__empty-text {
    font: var(--dokk-style-body);
    color: var(--dokk-comp-sidebar-item-fg-muted);
  }

  .dokk-sidebar__spacer {
    flex: 1;
  }

  .dokk-sidebar__footer {
    padding: var(--dokk-spacing-sm);
    display: flex;
    flex-direction: column;
    gap: 2px;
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
      transition: transform var(--dokk-motion-duration-medium) cubic-bezier(0.22, 1, 0.36, 1);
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

    .dokk-sidebar__overlay[onclick] {
      display: block;
    }
  }
</style>
