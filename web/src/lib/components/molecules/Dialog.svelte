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
    border: var(--dokk-borderWidth-thin) solid
      var(--dokk-comp-button-secondary-border);
    background: var(--dokk-comp-button-secondary-bg);
    color: var(--dokk-comp-button-secondary-fg);
    font: var(--dokk-style-caption);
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
    width: min(420px, calc(100vw - 32px));
    transform: translate(-50%, -50%);
    padding: var(--dokk-spacing-lg);
    border-radius: var(--dokk-radius-lg);
    border: var(--dokk-borderWidth-thin) solid
      var(--dokk-semantic-surfaceContainerHigh);
    background: var(--dokk-semantic-surfaceRaised);
    color: var(--dokk-semantic-onSurface);
    box-shadow: var(--dokk-elevation-shadow-level3);
  }

  .dokk-dialog__header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dokk-spacing-md);
    margin-bottom: var(--dokk-spacing-sm);
  }

  :global(.dokk-dialog__title) {
    margin: 0;
    font: var(--dokk-style-headline);
  }

  :global(.dokk-dialog__description) {
    margin: 0 0 var(--dokk-spacing-md);
    color: var(--dokk-semantic-onSurfaceSecondary);
    font: var(--dokk-style-body);
  }
</style>
