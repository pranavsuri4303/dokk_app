<script lang="ts">
  import { DropdownMenu } from 'bits-ui';

  let {
    label = 'Menu',
    items = [],
    onselect
  }: {
    label?: string;
    items?: { id: string; label: string }[];
    onselect?: (id: string) => void;
  } = $props();
</script>

<DropdownMenu.Root>
  <DropdownMenu.Trigger class="dokk-menu__trigger">{label}</DropdownMenu.Trigger>
  <DropdownMenu.Portal>
    <DropdownMenu.Content class="dokk-menu__content" sideOffset={4}>
      {#each items as item (item.id)}
        <DropdownMenu.Item
          class="dokk-menu__item"
          onSelect={() => onselect?.(item.id)}
        >
          {item.label}
        </DropdownMenu.Item>
      {/each}
    </DropdownMenu.Content>
  </DropdownMenu.Portal>
</DropdownMenu.Root>

<style>
  :global(.dokk-menu__trigger) {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    height: var(--dokk-controlSize-sm-height);
    padding: 0 var(--dokk-controlSize-sm-padding-x);
    border-radius: var(--dokk-radius-md);
    border: var(--dokk-hairline-width) solid transparent;
    box-shadow: inset 0 0 0 var(--dokk-hairline-width)
      var(--dokk-comp-button-secondary-border);
    background: var(--dokk-comp-button-secondary-bg);
    color: var(--dokk-comp-button-secondary-fg);
    font: var(--dokk-style-small);
    cursor: pointer;
  }

  :global(.dokk-menu__trigger:focus-visible) {
    outline: var(--dokk-borderWidth-focusRing) solid
      var(--dokk-semantic-focusRing);
    outline-offset: var(--dokk-spacing-xxxs);
  }

  :global(.dokk-menu__content) {
    z-index: var(--dokk-zIndex-dropdown);
    display: flex;
    flex-direction: column;
    min-width: min(
      var(--dokk-component-menu-min-width),
      calc(100vw - var(--dokk-spacing-xl))
    );
    max-width: min(
      var(--dokk-component-menu-max-width),
      calc(100vw - var(--dokk-spacing-xl))
    );
    padding: var(--dokk-component-menu-padding);
    border-radius: var(--dokk-radius-xl);
    border: var(--dokk-hairline-width) solid var(--dokk-comp-dialog-border);
    background: var(--dokk-comp-menu-bg);
    color: var(--dokk-comp-menu-fg);
    box-shadow: var(--dokk-elevation-shadow-level2);
  }

  :global(.dokk-menu__item) {
    display: flex;
    align-items: center;
    gap: var(--dokk-component-menu-item-gap);
    width: 100%;
    min-height: var(--dokk-component-menu-item-height);
    padding: var(--dokk-component-menu-item-padding-y)
      var(--dokk-component-menu-item-padding-x);
    border: none;
    border-radius: var(--dokk-radius-lg);
    background: transparent;
    color: var(--dokk-comp-menu-fg);
    font: var(--dokk-style-subhead);
    text-align: left;
    cursor: pointer;
  }

  :global(.dokk-menu__item[data-highlighted]),
  :global(.dokk-menu__item:focus-visible) {
    background: var(--dokk-semantic-surfaceContainerHigh);
    outline: none;
  }

  :global(.dokk-menu__item[data-disabled]) {
    opacity: var(--dokk-opacity-disabled);
    cursor: not-allowed;
  }
</style>
