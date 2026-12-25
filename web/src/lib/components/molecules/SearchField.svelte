<script lang="ts">
  import Input from '../atoms/Input.svelte';
  import Icon from '../atoms/Icon.svelte';

  let {
    value = $bindable(''),
    placeholder = 'Search',
    ariaLabel = 'Search',
    oninput
  }: {
    value?: string;
    placeholder?: string;
    ariaLabel?: string;
    oninput?: (e: Event) => void;
  } = $props();
</script>

<div class="dokk-search">
  <Icon name="search" size="sm" />
  <Input type="search" bind:value {placeholder} {ariaLabel} {oninput} />
</div>

<style>
  .dokk-search {
    position: relative;
    display: flex;
    align-items: center;
    width: 100%;
  }

  .dokk-search :global(.dokk-icon) {
    position: absolute;
    left: var(--dokk-component-input-padding-x);
    pointer-events: none;
    color: var(--dokk-comp-input-placeholder-fg);
    z-index: 1;
  }

  .dokk-search :global(.dokk-input-wrap) {
    padding-left: calc(var(--dokk-component-input-padding-x) + var(--dokk-iconSize-sm) + var(--dokk-spacing-sm));
  }
</style>