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
    padding: var(--dokk-component-menu-padding);
    border-radius: var(--dokk-radius-xl);
    background: var(--dokk-semantic-surfaceContainerLow);
  }

  :global(.dokk-tabs__trigger) {
    display: inline-flex;
    flex: 1;
    align-items: center;
    justify-content: center;
    height: var(--dokk-component-menu-item-height);
    padding: 0 var(--dokk-spacing-md);
    border: var(--dokk-hairline-width) solid transparent;
    border-radius: var(--dokk-radius-lg);
    background: transparent;
    color: var(--dokk-semantic-onSurfaceSecondary);
    font-size: var(--dokk-font-size-body);
    line-height: var(--dokk-lineHeight-body);
    font-weight: var(--dokk-font-weight-regular);
    cursor: pointer;
    transition:
      color var(--dokk-motion-duration-short) var(--dokk-motion-easing-standard),
      background-color var(--dokk-motion-duration-short)
        var(--dokk-motion-easing-standard);
  }

  :global(.dokk-tabs__trigger:focus-visible) {
    outline: var(--dokk-borderWidth-focusRing) solid
      var(--dokk-semantic-focusRing);
    outline-offset: calc(-1 * var(--dokk-borderWidth-focusRing));
  }

  :global(.dokk-tabs__trigger:disabled) {
    opacity: var(--dokk-opacity-disabled);
    cursor: not-allowed;
  }

  @media (hover: hover) {
    :global(.dokk-tabs__trigger:hover:not(:disabled)) {
      color: var(--dokk-semantic-onSurface);
    }
  }

  :global(.dokk-tabs__trigger[data-state='active']) {
    border-color: var(--dokk-semantic-outlineVariant);
    background: var(--dokk-semantic-surfaceRaised);
    color: var(--dokk-semantic-onSurface);
    font-weight: var(--dokk-font-weight-medium);
  }

  :global(.dokk-tabs__content) {
    color: var(--dokk-semantic-onSurface);
    font: var(--dokk-style-body);
  }
</style>
