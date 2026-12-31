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
    <Icon name="chevronDown" size="compact" />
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
                <Icon name="check" size="compact" />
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
    gap: var(--dokk-spacing-tight);
    min-width: min(
      var(--dokk-component-menu-min-width),
      calc(100vw - var(--dokk-spacing-xl))
    );
    height: var(--dokk-component-input-height);
    padding: 0 var(--dokk-component-input-padding-x);
    border-radius: var(--dokk-radius-lg);
    border: var(--dokk-hairline-width) solid var(--dokk-comp-input-border);
    background: var(--dokk-comp-input-bg);
    color: var(--dokk-comp-input-fg);
    font: var(--dokk-style-body);
    cursor: pointer;
  }

  :global(.dokk-select__trigger:focus-visible) {
    outline: var(--dokk-borderWidth-focusRing) solid
      var(--dokk-semantic-focusRing);
    outline-offset: var(--dokk-spacing-xxxs);
  }

  :global(.dokk-select__trigger[data-state='open']),
  :global(.dokk-select__trigger:focus-within) {
    border-color: var(--dokk-semantic-focusRing);
    box-shadow: 0 0 0 var(--dokk-borderWidth-focusRing)
      color-mix(in srgb, var(--dokk-semantic-focusRing) 25%, transparent);
  }

  :global(.dokk-select__trigger:disabled) {
    opacity: var(--dokk-opacity-disabled);
    cursor: not-allowed;
  }

  :global(.dokk-select__content) {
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

  :global(.dokk-select__item) {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dokk-component-menu-item-gap);
    min-height: var(--dokk-component-menu-item-height);
    padding: var(--dokk-component-menu-item-padding-y)
      var(--dokk-component-menu-item-padding-x);
    border-radius: var(--dokk-radius-lg);
    color: var(--dokk-comp-menu-fg);
    font: var(--dokk-style-subhead);
    cursor: pointer;
  }

  :global(.dokk-select__item[data-highlighted]),
  :global(.dokk-select__item:focus-visible) {
    background: var(--dokk-semantic-surfaceContainerHigh);
    outline: none;
  }
</style>
