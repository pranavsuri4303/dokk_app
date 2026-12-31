<script lang="ts">
  import { Checkbox } from 'bits-ui';
  import Icon from './Icon.svelte';

  let {
    checked = $bindable(false),
    disabled = false,
    id = '',
    label = ''
  }: {
    checked?: boolean;
    disabled?: boolean;
    id?: string;
    label?: string;
  } = $props();
</script>

<label class="dokk-checkbox" data-disabled={disabled}>
  <Checkbox.Root
    class="dokk-checkbox__control"
    bind:checked
    {disabled}
    {id}
    aria-label={label || undefined}
  >
    {#snippet children({ checked: isChecked })}
      {#if isChecked}
        <Icon name="check" size="xs" />
      {/if}
    {/snippet}
  </Checkbox.Root>
  {#if label}
    <span class="dokk-checkbox__label">{label}</span>
  {/if}
</label>

<style>
  .dokk-checkbox {
    display: inline-flex;
    align-items: center;
    gap: var(--dokk-spacing-sm);
    cursor: pointer;
    color: var(--dokk-semantic-onSurface);
    font: var(--dokk-style-body);
  }

  .dokk-checkbox[data-disabled='true'] {
    cursor: not-allowed;
    color: var(--dokk-semantic-onSurfaceMuted);
  }

  .dokk-checkbox[data-disabled='true'] :global(.dokk-checkbox__control) {
    opacity: var(--dokk-opacity-disabledStrong);
  }

  .dokk-checkbox :global(.dokk-checkbox__control) {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--dokk-iconSize-sm);
    height: var(--dokk-iconSize-sm);
    padding: 0;
    border-radius: var(--dokk-radius-sm);
    border: var(--dokk-hairline-width) solid var(--dokk-comp-input-border);
    background: var(--dokk-comp-input-bg);
    color: var(--dokk-semantic-onAccent);
    cursor: pointer;
  }

  .dokk-checkbox :global(.dokk-checkbox__control[data-state='checked']) {
    background: var(--dokk-semantic-accent);
    border-color: var(--dokk-semantic-accent);
  }

  .dokk-checkbox :global(.dokk-checkbox__control:focus-visible) {
    outline: var(--dokk-borderWidth-focusRing) solid var(--dokk-semantic-focusRing);
    outline-offset: var(--dokk-spacing-xxxs);
  }
</style>
