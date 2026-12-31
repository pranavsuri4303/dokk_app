<script lang="ts">
  let {
    active = false,
    disabled = false,
    onclick,
    children
  }: {
    active?: boolean;
    disabled?: boolean;
    onclick?: (e: MouseEvent) => void;
    children?: import('svelte').Snippet;
  } = $props();
</script>

{#if onclick}
  <button
    type="button"
    class="dokk-pill dokk-pill--interactive"
    data-active={active}
    {disabled}
    {onclick}
  >
    {@render children?.()}
  </button>
{:else}
  <span class="dokk-pill" data-active={active}>
    {@render children?.()}
  </span>
{/if}

<style>
  .dokk-pill {
    display: inline-flex;
    align-items: center;
    gap: var(--dokk-component-pill-gap);
    height: var(--dokk-pill-height, var(--dokk-component-pill-height));
    padding: 0 var(--dokk-component-pill-padding-x);
    border: none;
    border-radius: var(--dokk-radius-pill);
    corner-shape: var(--dokk-cornerShape-round);
    font: var(--dokk-style-small);
    color: var(--dokk-pill-color, var(--dokk-semantic-onSurfaceSecondary));
    background: var(--dokk-semantic-surfaceRaised);
  }

  .dokk-pill--interactive {
    cursor: pointer;
  }

  @media (hover: hover) {
    .dokk-pill--interactive:hover:where(:not(:disabled):not([data-active='true'])) {
      background: color-mix(
        in srgb,
        var(--dokk-semantic-onSurface) 6%,
        transparent
      );
    }
  }

  .dokk-pill[data-active='true'] {
    color: var(--dokk-semantic-onSurface);
    background: var(--dokk-comp-button-ghost-active-bg);
    box-shadow: inset 0 0 0 var(--dokk-hairline-width)
      var(--dokk-semantic-outline);
  }

  .dokk-pill--interactive:disabled {
    cursor: default;
    opacity: var(--dokk-opacity-disabled);
  }

  .dokk-pill--interactive:focus-visible {
    outline: var(--dokk-borderWidth-focusRing) solid var(--dokk-semantic-focusRing);
    outline-offset: var(--dokk-spacing-xxxs);
  }
</style>
