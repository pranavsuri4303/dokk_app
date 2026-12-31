<script lang="ts">
  import Icon from '../atoms/Icon.svelte';
  import IconButton from '../atoms/IconButton.svelte';

  let {
    collapsed = false,
    ontoggle,
  }: {
    collapsed?: boolean;
    ontoggle?: () => void;
  } = $props();
</script>

<header class="dokk-sidebar-header" data-collapsed={collapsed}>
  <span class="dokk-sidebar-header__brand">
    <span class="dokk-sidebar-header__brandmark" aria-hidden="true">
      <Icon name="chat" size="sm" />
    </span>
    {#if !collapsed}
      <span class="dokk-sidebar-header__brandname">Dokk</span>
    {/if}
  </span>
  <IconButton
    icon={collapsed ? 'panelRight' : 'panelLeft'}
    label={collapsed ? 'Expand sidebar' : 'Collapse sidebar'}
    variant="ghost"
    size="sm"
    pressed={collapsed}
    onclick={ontoggle}
  />
</header>

<style>
  .dokk-sidebar-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dokk-spacing-sm);
    height: calc(var(--dokk-spacing-nav) + var(--dokk-spacing-lgPlus));
    padding: var(--dokk-spacing-sm) 0 var(--dokk-spacing-sm)
      var(--dokk-spacing-sm);
    box-sizing: border-box;
    overflow: hidden;
    flex: none;
  }

  .dokk-sidebar-header[data-collapsed='true'] {
    height: var(--dokk-spacing-control);
    justify-content: flex-start;
    padding: 0;
    margin-bottom: var(--dokk-spacing-md);
    overflow: visible;
  }

  .dokk-sidebar-header__brand {
    display: inline-flex;
    align-items: center;
    gap: var(--dokk-spacing-sm);
    min-width: 0;
    color: var(--dokk-semantic-onSurface);
  }

  .dokk-sidebar-header[data-collapsed='true'] .dokk-sidebar-header__brand {
    display: none;
  }

  .dokk-sidebar-header__brandmark {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--dokk-spacing-xl);
    height: var(--dokk-spacing-xl);
    border-radius: var(--dokk-radius-md);
    background: var(--dokk-semantic-surfaceContainerHigh);
    color: var(--dokk-semantic-onSurface);
    flex-shrink: 0;
  }

  .dokk-sidebar-header__brandname {
    font: var(--dokk-style-headline);
    font-weight: var(--dokk-font-weight-semibold);
    letter-spacing: 0.04em;
    color: var(--dokk-semantic-onSurface);
  }

  .dokk-sidebar-header[data-collapsed='true'] :global(.dokk-icon-btn) {
    width: var(--dokk-component-sidebar-rail-control);
    height: var(--dokk-component-sidebar-rail-control);
    border-radius: var(--dokk-radius-lg);
  }
</style>
