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
    border: var(--dokk-borderWidth-thin) solid var(--dokk-comp-button-secondary-border);
    background: var(--dokk-comp-button-secondary-bg);
    color: var(--dokk-comp-button-secondary-fg);
    font: var(--dokk-style-caption);
    cursor: pointer;
  }

  :global(.dokk-menu__content) {
    z-index: var(--dokk-zIndex-dropdown);
    min-width: 160px;
    padding: var(--dokk-spacing-xs);
    border-radius: var(--dokk-radius-md);
    border: var(--dokk-borderWidth-thin) solid var(--dokk-semantic-surfaceContainerHigh);
    background: var(--dokk-semantic-surfaceRaised);
    box-shadow: var(--dokk-elevation-shadow-level2);
  }

  :global(.dokk-menu__item) {
    display: flex;
    align-items: center;
    height: var(--dokk-controlSize-sm-height);
    padding: 0 var(--dokk-spacing-sm);
    border-radius: var(--dokk-radius-sm);
    color: var(--dokk-semantic-onSurface);
    font: var(--dokk-style-caption);
    cursor: pointer;
  }

  :global(.dokk-menu__item[data-highlighted]) {
    background: var(--dokk-semantic-surfaceContainerHigh);
  }
</style>
