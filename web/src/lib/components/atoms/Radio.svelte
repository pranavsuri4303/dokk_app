<script lang="ts">
  import { RadioGroup } from 'bits-ui';

  let {
    value,
    label = '',
    disabled = false,
    id = ''
  }: {
    value: string;
    label?: string;
    disabled?: boolean;
    id?: string;
  } = $props();
</script>

<label class="dokk-radio" data-disabled={disabled}>
  <RadioGroup.Item
    class="dokk-radio__control"
    {value}
    {disabled}
    {id}
    aria-label={label || undefined}
  >
    {#snippet children({ checked })}
      {#if checked}
        <span class="dokk-radio__dot"></span>
      {/if}
    {/snippet}
  </RadioGroup.Item>
  {#if label}
    <span class="dokk-radio__label">{label}</span>
  {/if}
</label>

<style>
  .dokk-radio {
    display: inline-flex;
    align-items: center;
    gap: var(--dokk-spacing-sm);
    cursor: pointer;
    color: var(--dokk-semantic-onSurface);
    font: var(--dokk-style-body);
  }

  .dokk-radio[data-disabled='true'] {
    cursor: not-allowed;
    color: var(--dokk-semantic-onSurfaceMuted);
  }

  .dokk-radio[data-disabled='true'] :global(.dokk-radio__control) {
    opacity: var(--dokk-opacity-disabledStrong);
  }

  .dokk-radio :global(.dokk-radio__control) {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--dokk-iconSize-sm);
    height: var(--dokk-iconSize-sm);
    padding: 0;
    border-radius: var(--dokk-radius-pill);
    corner-shape: var(--dokk-cornerShape-round);
    border: var(--dokk-hairline-width) solid var(--dokk-comp-input-border);
    background: var(--dokk-comp-input-bg);
    cursor: pointer;
  }

  .dokk-radio :global(.dokk-radio__control[data-state='checked']) {
    border-color: var(--dokk-semantic-accent);
  }

  .dokk-radio :global(.dokk-radio__control:focus-visible) {
    outline: var(--dokk-borderWidth-focusRing) solid var(--dokk-semantic-focusRing);
    outline-offset: var(--dokk-spacing-xxxs);
  }

  .dokk-radio__dot {
    width: var(--dokk-spacing-sm);
    height: var(--dokk-spacing-sm);
    border-radius: var(--dokk-radius-pill);
    corner-shape: var(--dokk-cornerShape-round);
    background: var(--dokk-semantic-accent);
  }
</style>
