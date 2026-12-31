<script lang="ts">
  import { Tabs } from 'bits-ui';

  let {
    value = $bindable(''),
    tabs = [],
    children
  }: {
    value?: string;
    tabs?: { value: string; label: string }[];
    children?: import('svelte').Snippet<[string]>;
  } = $props();
</script>

<Tabs.Root class="dokk-tabs" bind:value>
  <Tabs.List class="dokk-tabs__list">
    {#each tabs as tab (tab.value)}
      <Tabs.Trigger class="dokk-tabs__trigger" value={tab.value}>
        {tab.label}
      </Tabs.Trigger>
    {/each}
  </Tabs.List>
  {#each tabs as tab (tab.value)}
    <Tabs.Content class="dokk-tabs__content" value={tab.value}>
      {@render children?.(tab.value)}
    </Tabs.Content>
  {/each}
</Tabs.Root>

<style>
  :global(.dokk-tabs) {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-md);
  }

  :global(.dokk-tabs__list) {
    display: inline-flex;
    gap: var(--dokk-spacing-xs);
    padding: var(--dokk-spacing-xs);
    border-radius: var(--dokk-radius-md);
    background: var(--dokk-semantic-surfaceContainerLow);
  }

  :global(.dokk-tabs__trigger) {
    height: var(--dokk-controlSize-sm-height);
    padding: 0 var(--dokk-controlSize-sm-padding-x);
    border: none;
    border-radius: var(--dokk-radius-sm);
    background: transparent;
    color: var(--dokk-semantic-onSurfaceSecondary);
    font: var(--dokk-style-caption);
    cursor: pointer;
  }

  :global(.dokk-tabs__trigger:focus-visible) {
    outline: 2px solid var(--dokk-semantic-focusRing);
    outline-offset: 2px;
  }

  :global(.dokk-tabs__trigger:disabled) {
    opacity: var(--dokk-opacity-disabled);
    cursor: not-allowed;
  }

  :global(.dokk-tabs__trigger[data-state='active']) {
    background: var(--dokk-semantic-surfaceRaised);
    color: var(--dokk-semantic-onSurface);
    font-weight: var(--dokk-font-weight-semibold);
  }

  :global(.dokk-tabs__content) {
    color: var(--dokk-semantic-onSurface);
    font: var(--dokk-style-body);
  }
</style>
