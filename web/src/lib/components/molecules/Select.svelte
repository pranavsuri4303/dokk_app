<script lang="ts">
  import { Select } from 'bits-ui';
  import Icon from '../atoms/Icon.svelte';

  let {
    value = $bindable(''),
    options = [],
    placeholder = 'Select',
    disabled = false,
    ariaLabel = 'Select',
    onchange
  }: {
    value?: string;
    options?: { value: string; label: string }[];
    placeholder?: string;
    disabled?: boolean;
    ariaLabel?: string;
    onchange?: (value: string) => void;
  } = $props();

  const selectedLabel = $derived(
    options.find((option) => option.value === value)?.label ?? placeholder
  );
</script>

<Select.Root
  type="single"
  bind:value
  {disabled}
  items={options}
  onValueChange={(next) => onchange?.(next)}
>
  <Select.Trigger class="dokk-select__trigger" aria-label={ariaLabel}>
    <span class="dokk-select__value">{selectedLabel}</span>
    <Icon name="chevronDown" size="sm" />
  </Select.Trigger>
  <Select.Portal>
    <Select.Content class="dokk-select__content" sideOffset={4}>
      <Select.Viewport>
        {#each options as option (option.value)}
          <Select.Item
            class="dokk-select__item"
            value={option.value}
            label={option.label}
          >
            {#snippet children({ selected })}
              <span>{option.label}</span>
              {#if selected}
                <Icon name="check" size="sm" />
              {/if}
            {/snippet}
          </Select.Item>
        {/each}
      </Select.Viewport>
    </Select.Content>
  </Select.Portal>
</Select.Root>

<style>
  :global(.dokk-select__trigger) {
    display: inline-flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dokk-spacing-sm);
    min-width: calc(var(--dokk-component-menu-item-height) * 5);
    height: var(--dokk-controlSize-sm-height);
    padding: 0 var(--dokk-controlSize-sm-padding-x);
    border-radius: var(--dokk-radius-md);
    border: var(--dokk-borderWidth-thin) solid var(--dokk-comp-input-border);
    background: var(--dokk-comp-input-bg);
    color: var(--dokk-comp-input-fg);
    font: var(--dokk-style-caption);
    cursor: pointer;
  }

  :global(.dokk-select__trigger:focus-visible) {
    outline: 2px solid var(--dokk-semantic-focusRing);
    outline-offset: 2px;
  }

  :global(.dokk-select__trigger[data-state='open']) {
    border-color: var(--dokk-semantic-focusRing);
    box-shadow: 0 0 0 2px
      color-mix(in srgb, var(--dokk-semantic-focusRing) 25%, transparent);
  }

  :global(.dokk-select__trigger:disabled) {
    opacity: var(--dokk-opacity-disabled);
    cursor: not-allowed;
  }

  :global(.dokk-select__content) {
    z-index: var(--dokk-zIndex-dropdown);
    min-width: calc(var(--dokk-component-menu-item-height) * 5);
    padding: var(--dokk-component-menu-padding);
    border-radius: var(--dokk-radius-lg);
    border: var(--dokk-borderWidth-hairline) solid var(--dokk-comp-dialog-border);
    background: var(--dokk-comp-menu-bg);
    color: var(--dokk-comp-menu-fg);
    box-shadow: var(--dokk-elevation-shadow-level2);
  }

  :global(.dokk-select__item) {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dokk-spacing-sm);
    height: var(--dokk-component-menu-item-height);
    padding: 0 var(--dokk-spacing-sm);
    border-radius: var(--dokk-radius-sm);
    color: var(--dokk-comp-menu-fg);
    font: var(--dokk-style-caption);
    cursor: pointer;
  }

  :global(.dokk-select__item[data-highlighted]) {
    background: var(--dokk-semantic-surfaceContainerHigh);
  }
</style>
