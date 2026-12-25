<script lang="ts">
  import Sidebar from './Sidebar.svelte';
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
    onsignout,
    children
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
    children?: import('svelte').Snippet;
  } = $props();
</script>

<div class="dokk-shell">
  <Sidebar
    {chats}
    {activeChatId}
    {onnewchat}
    {onselectchat}
    {onsearch}
    {chatsLoading}
    {chatsError}
    {onretrychats}
    {userName}
    {onsignout}
  />

  <main class="dokk-shell__main">
    <button
      class="dokk-shell__menu-btn"
      onclick={() => sidebar.toggleMobile()}
      aria-label="Open sidebar"
    >
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" width="20" height="20">
        <path d="M3 12h18M3 6h18M3 18h18" />
      </svg>
    </button>
    {@render children?.()}
  </main>
</div>

<style>
  .dokk-shell {
    display: flex;
    height: 100vh;
    width: 100vw;
    overflow: hidden;
    background: var(--dokk-semantic-background);
  }

  .dokk-shell__main {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    overflow-y: auto;
    position: relative;
  }

  .dokk-shell__menu-btn {
    display: none;
    position: absolute;
    top: var(--dokk-spacing-sm);
    left: var(--dokk-spacing-sm);
    z-index: calc(var(--dokk-zIndex-sticky) - 1);
    width: var(--dokk-hitTarget-web);
    height: var(--dokk-hitTarget-web);
    align-items: center;
    justify-content: center;
    border-radius: var(--dokk-radius-md);
    border: none;
    background: var(--dokk-semantic-surface);
    color: var(--dokk-semantic-onSurface);
    cursor: pointer;
    box-shadow: var(--dokk-elevation-shadow-level1);
    transition: background-color var(--dokk-motion-duration-short) var(--dokk-motion-easing-standard);
  }

  .dokk-shell__menu-btn:hover {
    background: var(--dokk-semantic-surfaceRaised);
  }

  @media (max-width: 768px) {
    .dokk-shell__menu-btn {
      display: flex;
    }
  }
</style>