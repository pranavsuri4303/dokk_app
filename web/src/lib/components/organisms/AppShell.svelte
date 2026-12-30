<script lang="ts">
  import Sidebar from './Sidebar.svelte';
  import IconButton from '../atoms/IconButton.svelte';
  import { sidebar } from '$stores/sidebar.svelte';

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
    onsettings,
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
    onsettings?: () => void;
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
    {onsettings}
  />

  <main class="dokk-shell__main">
    <div class="dokk-shell__menu-btn">
      <IconButton
        icon="menu"
        label="Open sidebar"
        variant="secondary"
        size="lg"
        onclick={() => {
          sidebar.setExpanded(true);
          sidebar.toggleMobile();
        }}
      />
    </div>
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
  }

  @media (max-width: 768px) {
    .dokk-shell__menu-btn {
      display: flex;
    }
  }
</style>
