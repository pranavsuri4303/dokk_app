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
    min-width: 160px;
    height: var(--dokk-controlSize-sm-height);
    padding: 0 var(--dokk-controlSize-sm-padding-x);
    border-radius: var(--dokk-radius-md);
    border: var(--dokk-borderWidth-thin) solid var(--dokk-comp-input-border);
    background: var(--dokk-comp-input-bg);
    color: var(--dokk-comp-input-fg);
    font: var(--dokk-style-caption);
    cursor: pointer;
  }

  :global(.dokk-select__content) {
    z-index: var(--dokk-zIndex-dropdown);
    min-width: 160px;
    padding: var(--dokk-spacing-xs);
    border-radius: var(--dokk-radius-md);
    border: var(--dokk-borderWidth-thin) solid var(--dokk-semantic-surfaceContainerHigh);
    background: var(--dokk-semantic-surfaceRaised);
    box-shadow: var(--dokk-elevation-shadow-level2);
  }

  :global(.dokk-select__item) {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dokk-spacing-sm);
    height: var(--dokk-controlSize-sm-height);
    padding: 0 var(--dokk-spacing-sm);
    border-radius: var(--dokk-radius-sm);
    color: var(--dokk-semantic-onSurface);
    font: var(--dokk-style-caption);
    cursor: pointer;
  }

  :global(.dokk-select__item[data-highlighted]) {
    background: var(--dokk-semantic-surfaceContainerHigh);
  }
</style>
