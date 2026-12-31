<script lang="ts">
  import SidebarItem from '../molecules/SidebarItem.svelte';

  let {
    collapsed = false,
    userName = '',
    onsettings,
    onsignout,
  }: {
    collapsed?: boolean;
    userName?: string;
    onsettings?: () => void;
    onsignout?: () => void;
  } = $props();
</script>

<section class="dokk-sidebar-footer" data-collapsed={collapsed}>
  <SidebarItem
    label="Providers"
    icon="settings"
    muted={collapsed}
    onclick={() => onsettings?.()}
  />
  <SidebarItem label={userName || 'User'} icon="user" muted={collapsed} />
  {#if onsignout}
    <SidebarItem
      label="Sign out"
      icon="logOut"
      muted={collapsed}
      onclick={() => onsignout?.()}
    />
  {/if}
</section>

<style>
  .dokk-sidebar-footer {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-xxxs);
    padding: var(--dokk-spacing-sm) 0 0;
    border-top: var(--dokk-hairline-width) solid
      var(--dokk-semantic-surfaceContainerHigh);
    flex: none;
  }

  .dokk-sidebar-footer[data-collapsed='true'] {
    align-items: center;
    padding-left: 0;
    padding-right: 0;
    gap: var(--dokk-spacing-md);
  }

  .dokk-sidebar-footer[data-collapsed='true'] :global(.dokk-sidebar-item) {
    justify-content: center;
    gap: 0;
    width: var(--dokk-component-sidebar-rail-control);
    height: var(--dokk-component-sidebar-rail-control);
    padding: 0;
  }

  .dokk-sidebar-footer[data-collapsed='true']
    :global(.dokk-sidebar-item__label),
  .dokk-sidebar-footer[data-collapsed='true']
    :global(.dokk-sidebar-item__badge),
  .dokk-sidebar-footer[data-collapsed='true']
    :global(.dokk-sidebar-item__meta) {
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
</style>
