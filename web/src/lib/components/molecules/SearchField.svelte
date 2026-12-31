<script lang="ts">
  import Input from '../atoms/Input.svelte';
  import Icon from '../atoms/Icon.svelte';

  let {
    value = $bindable(''),
    placeholder = 'Search',
    ariaLabel = 'Search',
    label = '',
    variant = 'plain',
    oninput
  }: {
    value?: string;
    placeholder?: string;
    ariaLabel?: string;
    label?: string;
    variant?: 'plain' | 'float';
    oninput?: (e: Event) => void;
  } = $props();

  const floating = $derived(variant === 'float' && label.length > 0);
</script>

<div class="dokk-search" data-variant={variant} data-labeled={floating}>
  <Icon name="search" size="compact" />
  <Input
    type="search"
    bind:value
    {placeholder}
    {ariaLabel}
    label={floating ? label : ''}
    {oninput}
  />
</div>

<style>
  .dokk-search {
    position: relative;
    display: flex;
    align-items: center;
    align-self: start;
    gap: var(--dokk-spacing-tight);
    width: 100%;
  }

  .dokk-search :global(.dokk-icon) {
    position: absolute;
    top: 50%;
    left: var(--dokk-component-input-padding-x);
    transform: translateY(-50%);
    pointer-events: none;
    color: var(--dokk-comp-input-placeholder-fg);
    z-index: 1;
  }

  .dokk-search[data-labeled='true'] :global(.dokk-icon) {
    left: var(--dokk-spacing-md);
  }

  .dokk-search :global(div.dokk-input-wrap) {
    padding-left: calc(
      var(--dokk-component-input-padding-x) + var(--dokk-iconSize-compact) +
        var(--dokk-spacing-tight)
    );
  }

  .dokk-search[data-labeled='true'] :global(div.dokk-input-wrap) {
    padding-left: calc(
      var(--dokk-spacing-md) + var(--dokk-iconSize-compact) +
        var(--dokk-spacing-tight)
    );
  }

  .dokk-search[data-labeled='true'] :global(.dokk-input__label) {
    left: calc(
      var(--dokk-spacing-md) + var(--dokk-iconSize-compact) +
        var(--dokk-spacing-tight)
    );
  }

  .dokk-search :global(.dokk-input) {
    font: var(--dokk-style-subhead);
  }

  @media (pointer: coarse) {
    .dokk-search :global(.dokk-input) {
      font-size: var(--dokk-font-size-bodyLarge);
    }
  }
</style>
