<script lang="ts">
  import { Dialog } from 'bits-ui';
  import IconButton from '../atoms/IconButton.svelte';

  let {
    open = $bindable(false),
    title = '',
    description = '',
    triggerLabel = 'Open',
    children
  }: {
    open?: boolean;
    title?: string;
    description?: string;
    triggerLabel?: string;
    children?: import('svelte').Snippet;
  } = $props();
</script>

<Dialog.Root bind:open>
  <Dialog.Trigger class="dokk-dialog__trigger">{triggerLabel}</Dialog.Trigger>
  <Dialog.Portal>
    <Dialog.Overlay class="dokk-dialog__overlay" />
    <Dialog.Content class="dokk-dialog__content">
      <div class="dokk-dialog__header">
        <Dialog.Title class="dokk-dialog__title">{title}</Dialog.Title>
        <Dialog.Close>
          {#snippet child({ props })}
            <IconButton
              icon="x"
              label="Close"
              variant="ghost"
              size="sm"
              {...props}
            />
          {/snippet}
        </Dialog.Close>
      </div>
      {#if description}
        <Dialog.Description class="dokk-dialog__description">
          {description}
        </Dialog.Description>
      {/if}
      <div class="dokk-dialog__body">
        {@render children?.()}
      </div>
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>

<style>
  :global(.dokk-dialog__trigger) {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    height: var(--dokk-controlSize-sm-height);
    padding: 0 var(--dokk-controlSize-sm-padding-x);
    border-radius: var(--dokk-radius-md);
    border: var(--dokk-hairline-width) solid transparent;
    box-shadow: inset 0 0 0 var(--dokk-hairline-width)
      var(--dokk-comp-button-secondary-border);
    background: var(--dokk-comp-button-secondary-bg);
    color: var(--dokk-comp-button-secondary-fg);
    font: var(--dokk-style-small);
    cursor: pointer;
  }

  :global(.dokk-dialog__overlay) {
    position: fixed;
    inset: 0;
    z-index: var(--dokk-zIndex-overlay);
    background: color-mix(
      in srgb,
      var(--dokk-semantic-surfaceDim) 72%,
      transparent
    );
  }

  :global(.dokk-dialog__content) {
    position: fixed;
    top: 50%;
    left: 50%;
    z-index: var(--dokk-zIndex-modal);
    display: flex;
    flex-direction: column;
    gap: var(--dokk-component-dialog-gap);
    width: min(
      var(--dokk-component-dialog-max-width),
      calc(100vw - var(--dokk-spacing-xl) - var(--dokk-spacing-xl))
    );
    transform: translate(-50%, -50%);
    padding: 0 0 var(--dokk-component-dialog-padding-bottom);
    overflow: hidden;
    border-radius: var(--dokk-radius-panel);
    border: var(--dokk-hairline-width) solid var(--dokk-comp-dialog-border);
    background: var(--dokk-comp-dialog-bg);
    color: var(--dokk-semantic-onSurface);
    box-shadow: var(--dokk-elevation-shadow-level3);
  }

  :global(.dokk-dialog__content:focus) {
    outline: none;
  }

  :global(.dokk-dialog__content:focus-visible) {
    outline: var(--dokk-borderWidth-focusRing) solid
      var(--dokk-semantic-focusRing);
    outline-offset: var(--dokk-spacing-xxxs);
  }

  :global(.dokk-dialog__trigger:focus-visible) {
    outline: var(--dokk-borderWidth-focusRing) solid
      var(--dokk-semantic-focusRing);
    outline-offset: var(--dokk-spacing-xxxs);
  }

  .dokk-dialog__header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dokk-spacing-sm);
    padding: var(--dokk-component-dialog-padding-top)
      var(--dokk-component-dialog-padding-x) var(--dokk-spacing-md);
  }

  :global(.dokk-dialog__title) {
    margin: 0;
    font-size: var(--dokk-font-size-bodyLarge);
    line-height: var(--dokk-lineHeight-body);
    font-weight: var(--dokk-font-weight-medium);
    color: var(--dokk-semantic-onSurface);
  }

  :global(.dokk-dialog__description) {
    margin: 0;
    padding: 0 var(--dokk-component-dialog-padding-x);
    color: var(--dokk-semantic-onSurface);
    font: var(--dokk-style-body);
  }

  .dokk-dialog__body {
    display: flex;
    flex-direction: column;
    min-width: 0;
    padding: 0 var(--dokk-component-dialog-padding-x);
  }
</style>
