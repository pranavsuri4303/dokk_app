<script lang="ts">
  import type { Snippet } from 'svelte';

  let {
    input = '',
    output = '',
    error = false,
    children
  }: {
    input?: string;
    output?: string;
    error?: boolean;
    children?: Snippet;
  } = $props();

  const showInput = $derived(input !== '');
  const showOutput = $derived(Boolean(children) || output !== '');
</script>

{#if showInput || showOutput}
  <div class="dokk-tool-io">
    {#if showInput}
      <div class="dokk-tool-io__section">
        <span class="dokk-tool-io__label">IN</span>
        <span class="dokk-tool-io__text">{input}</span>
      </div>
    {/if}
    {#if showInput && showOutput}
      <span class="dokk-tool-io__divider" aria-hidden="true"></span>
    {/if}
    {#if showOutput}
      <div class="dokk-tool-io__section">
        <span class="dokk-tool-io__label">OUT</span>
        <span class="dokk-tool-io__text" data-error={error || undefined}>
          {#if children}
            {@render children()}
          {:else}
            {output}
          {/if}
        </span>
      </div>
    {/if}
  </div>
{/if}

<style>
  .dokk-tool-io {
    display: grid;
    grid-template-columns: max-content minmax(0, 1fr);
    column-gap: var(--dokk-component-toolCallCard-io-column-gap);
    margin: var(--dokk-component-toolCallCard-detail-margin) 0
      var(--dokk-component-toolCallCard-detail-margin)
      var(--dokk-component-toolCallCard-detail-margin);
    border: var(--dokk-hairline-width) solid
      color-mix(in srgb, var(--dokk-semantic-onSurface) 6%, transparent);
    border-radius: var(--dokk-radius-xl);
    background: var(--dokk-semantic-codeSurface);
    font: var(--dokk-style-codeBlockSmall);
  }

  .dokk-tool-io__section {
    display: grid;
    grid-column: 1 / -1;
    grid-template-columns: subgrid;
    align-items: baseline;
    padding: var(--dokk-component-toolCallCard-io-padding-y)
      var(--dokk-component-toolCallCard-io-padding-x);
    max-height: var(--dokk-component-toolCallCard-io-section-max-height);
    overflow-y: auto;
  }

  .dokk-tool-io__section::-webkit-scrollbar-thumb {
    border: var(--dokk-component-terminalBlock-scrollbar-thumb-inset) solid
      transparent;
    background-clip: padding-box;
    border-radius: var(--dokk-radius-md);
  }

  .dokk-tool-io__section::-webkit-scrollbar-track {
    margin: var(--dokk-component-terminalBlock-scrollbar-track-margin) 0;
  }

  .dokk-tool-io__label {
    position: sticky;
    top: 0;
    align-self: start;
    background: var(--dokk-semantic-codeSurface);
    color: var(--dokk-semantic-onSurfaceMuted);
    user-select: none;
  }

  .dokk-tool-io__divider {
    grid-column: 1 / -1;
    height: var(--dokk-hairline-width);
    background: var(--dokk-semantic-outlineVariant);
  }

  .dokk-tool-io__text {
    min-width: 0;
    white-space: pre-wrap;
    overflow-wrap: break-word;
    color: var(--dokk-semantic-onSurfaceSecondary);
  }

  .dokk-tool-io__text[data-error] {
    color: var(--dokk-semantic-statusDangerPrimary);
  }
</style>
