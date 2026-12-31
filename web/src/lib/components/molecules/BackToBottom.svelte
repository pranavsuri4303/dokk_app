<script lang="ts">
  import Icon from '../atoms/Icon.svelte';

  let {
    visible = true,
    label = 'Back to bottom',
    onclick
  }: {
    visible?: boolean;
    label?: string;
    onclick: () => void;
  } = $props();
</script>

{#if visible}
  <button
    type="button"
    class="dokk-back-to-bottom"
    aria-label={label}
    {onclick}
  >
    <Icon name="chevronDown" size="sm" />
  </button>
{/if}

<style>
  .dokk-back-to-bottom {
    display: flex;
    align-items: center;
    justify-content: center;
    width: calc(var(--dokk-spacing-xxl) + var(--dokk-spacing-xxxs));
    height: calc(var(--dokk-spacing-xxl) + var(--dokk-spacing-xxxs));
    padding: 0;
    border: 0;
    border-radius: var(--dokk-radius-pill);
    corner-shape: var(--dokk-cornerShape-round);
    color: var(--dokk-semantic-onSurface);
    background: var(--dokk-semantic-surfaceRaised);
    box-shadow:
      inset 0 0 0 var(--dokk-hairline-width)
        var(--dokk-semantic-surfaceContainerHigh),
      var(--dokk-elevation-shadow-level2);
    cursor: pointer;
    pointer-events: auto;
  }

  @media (hover: hover) {
    .dokk-back-to-bottom:hover {
      background: var(--dokk-semantic-surfaceContainerHigh);
    }
  }

  .dokk-back-to-bottom:focus-visible {
    outline: var(--dokk-borderWidth-focusRing) solid
      var(--dokk-semantic-focusRing);
    outline-offset: var(--dokk-spacing-xxxs);
  }
</style>
