<script lang="ts">
  import SidebarHeader from './SidebarHeader.svelte';
  import SidebarSearch from './SidebarSearch.svelte';
  import SidebarChatList from './SidebarChatList.svelte';
  import SidebarFooter from './SidebarFooter.svelte';

  type ChatItem = {
    id: string;
    title: string;
    updatedAtSec?: number;
  };

  let {
    chats = [],
    activeChatId = '',
    collapsed = false,
    width = '',
    search = '',
    mobileOpen = false,
    drawer = false,
    onnewchat,
    onselectchat,
    onsearch,
    chatsLoading = false,
    chatsError = null,
    onretrychats,
    userName = '',
    onsignout,
    onsettings,
    ontoggle,
    onclosemobile,
  }: {
    chats?: ChatItem[];
    activeChatId?: string;
    collapsed?: boolean;
    width?: string;
    search?: string;
    mobileOpen?: boolean;
    drawer?: boolean;
    onnewchat?: () => void;
    onselectchat?: (id: string) => void;
    onsearch?: (query: string) => void;
    chatsLoading?: boolean;
    chatsError?: string | null;
    onretrychats?: () => void;
    userName?: string;
    onsignout?: () => void;
    onsettings?: () => void;
    ontoggle?: () => void;
    onclosemobile?: () => void;
  } = $props();
</script>

<aside
  class="dokk-sidebar"
  data-expanded={!collapsed}
  data-mobile-open={mobileOpen}
  data-drawer={drawer}
  style:--dokk-sidebar-width={width || undefined}
  aria-label="Sidebar"
>
  <nav class="dokk-sidebar__inner">
    <SidebarHeader {collapsed} {ontoggle} />
    <SidebarSearch {collapsed} {search} {onsearch} {onnewchat} />
    <SidebarChatList
      {chats}
      {activeChatId}
      {collapsed}
      loading={chatsLoading}
      error={chatsError}
      {onselectchat}
      onretry={onretrychats}
    />
    <SidebarFooter {collapsed} {userName} {onsettings} {onsignout} />
  </nav>
</aside>

{#if mobileOpen && !drawer}
  <button
    class="dokk-sidebar__overlay"
    onclick={onclosemobile}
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

    position: relative;
    display: flex;
    flex-direction: column;
    height: 100%;
    width: var(--dokk-sidebar-width, 100%);
    min-width: 0;
    background: var(--dokk-semantic-surface);
    overflow: hidden;
    z-index: var(--dokk-zIndex-sticky);
  }

  .dokk-sidebar[data-expanded='false'] {
    width: 100%;
  }

  .dokk-sidebar__inner {
    display: flex;
    flex-direction: column;
    height: 100%;
    width: 100%;
    min-width: 0;
    padding: var(--dokk-component-sidebar-block-pad)
      var(--dokk-component-sidebar-inline-pad);
    box-sizing: border-box;
    font: var(--dokk-style-body);
  }

  .dokk-sidebar[data-expanded='false'] .dokk-sidebar__inner {
    padding: calc(var(--dokk-spacing-lg) + var(--dokk-spacing-xxxs))
      var(--dokk-spacing-snug) var(--dokk-spacing-tight);
  }

  .dokk-sidebar :global(.dokk-sidebar-item) {
    gap: var(--dokk-component-sidebar-label-gap);
  }

  .dokk-sidebar__overlay {
    display: none;
    position: fixed;
    inset: 0;
    background: color-mix(
      in srgb,
      var(--dokk-color-neutral-1000) calc(var(--dokk-opacity-overlay) * 100%),
      transparent
    );
    z-index: calc(var(--dokk-zIndex-sticky) - 1);
    border: none;
    cursor: pointer;
  }

  @media (max-width: 768px) {
    .dokk-sidebar:not([data-drawer='true']) {
      position: fixed;
      left: 0;
      top: 0;
      height: 100vh;
      width: min(
        var(--dokk-sidebar-width, var(--dokk-layout-sidebar-defaultWidth)),
        calc(100vw - var(--dokk-layout-frame-drawerReserve))
      );
      z-index: var(--dokk-zIndex-overlay);
      transform: translateX(-100%);
      transition: transform var(--dokk-motion-duration-medium)
        var(--dokk-motion-easing-inOut);
      box-shadow: var(--dokk-elevation-shadow-level3);
    }

    .dokk-sidebar:not([data-drawer='true'])[data-mobile-open='true'] {
      transform: translateX(0);
    }

    .dokk-sidebar__overlay {
      display: block;
    }
  }
</style>
