<script lang="ts">
  import { RadioGroup } from 'bits-ui';
  import Radio from '../atoms/Radio.svelte';

  let {
    value = $bindable(''),
    options = [],
    disabled = false,
    name = '',
    ariaLabel = 'Options'
  }: {
    value?: string;
    options?: { value: string; label: string; disabled?: boolean }[];
    disabled?: boolean;
    name?: string;
    ariaLabel?: string;
  } = $props();
</script>

<RadioGroup.Root
  class="dokk-radio-group"
  bind:value
  {disabled}
  name={name || undefined}
  aria-label={ariaLabel}
>
  {#each options as option (option.value)}
    <Radio
      value={option.value}
      label={option.label}
      disabled={disabled || option.disabled}
    />
  {/each}
</RadioGroup.Root>

<style>
  :global(.dokk-radio-group) {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-sm);
  }
</style>
