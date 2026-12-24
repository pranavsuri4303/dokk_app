<script lang="ts">
  const paths: Record<string, string> = {
    plus: 'M12 5v14m-7-7h14',
    search: 'M21 21l-4.35-4.35M11 6a5 5 0 110 10 5 5 0 010-10z',
    chat: 'M21 15a2 2 0 01-2 2H7l-4 4V5a2 2 0 012-2h14a2 2 0 012 2z',
    chevronLeft: 'M15 18l-6-6 6-6',
    chevronRight: 'M9 18l6-6-6-6',
    user: 'M20 21v-2a4 4 0 00-4-4H8a4 4 0 00-4 4v2M12 3a4 4 0 110 8 4 4 0 010-8z',
    settings: 'M12 15a3 3 0 100-6 3 3 0 000 6zM19.4 15a1.65 1.65 0 00.33 1.82l.06.06a2 2 0 01-2.83 2.83l-.06-.06a1.65 1.65 0 00-1.82-.33 1.65 1.65 0 00-1 1.51V21a2 2 0 01-4 0v-.09A1.65 1.65 0 009 19.4a1.65 1.65 0 00-1.82.33l-.06.06a2 2 0 01-2.83-2.83l.06-.06A1.65 1.65 0 004.68 15a1.65 1.65 0 00-1.51-1H3a2 2 0 010-4h.09A1.65 1.65 0 004.6 9a1.65 1.65 0 00-.33-1.82l-.06-.06a2 2 0 012.83-2.83l.06.06A1.65 1.65 0 009 4.68a1.65 1.65 0 001-1.51V3a2 2 0 014 0v.09a1.65 1.65 0 001 1.51 1.65 1.65 0 001.82-.33l.06-.06a2 2 0 012.83 2.83l-.06.06A1.65 1.65 0 0019.4 9a1.65 1.65 0 001.51 1H21a2 2 0 010 4h-.09a1.65 1.65 0 00-1.51 1z',
    x: 'M18 6L6 18M6 6l12 12',
    check: 'M20 6L9 17l-5-5',
    alert: 'M12 22c5.523 0 10-4.477 10-10S17.523 2 12 2 2 6.477 2 12s4.477 10 10 10zM12 8v4M12 16h.01',
    info: 'M12 22c5.523 0 10-4.477 10-10S17.523 2 12 2 2 6.477 2 12s4.477 10 10 10zM12 16v-4M12 8h.01',
    externalLink: 'M18 13v6a2 2 0 01-2 2H5a2 2 0 01-2-2V8a2 2 0 012-2h6M15 3h6v6M10 14L21 3'
  };

  let {
    name,
    size = 'md'
  }: {
    name: string;
    size?: 'sm' | 'md' | 'lg' | 'xl' | 'display';
  } = $props();

  const path = $derived(paths[name] ?? '');
</script>

{#if path}
  <svg
    class="dokk-icon"
    data-size={size}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="2"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
  >
    <path d={path} />
  </svg>
{/if}

<style>
  .dokk-icon {
    flex-shrink: 0;
  }

  .dokk-icon[data-size='sm'] {
    width: var(--dokk-iconSize-sm);
    height: var(--dokk-iconSize-sm);
  }
  .dokk-icon[data-size='md'] {
    width: var(--dokk-iconSize-md);
    height: var(--dokk-iconSize-md);
  }
  .dokk-icon[data-size='lg'] {
    width: var(--dokk-iconSize-lg);
    height: var(--dokk-iconSize-lg);
  }
  .dokk-icon[data-size='xl'] {
    width: var(--dokk-iconSize-xl);
    height: var(--dokk-iconSize-xl);
  }
  .dokk-icon[data-size='display'] {
    width: var(--dokk-iconSize-display);
    height: var(--dokk-iconSize-display);
  }
</style>