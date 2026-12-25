<script lang="ts">
  let {
    variant = 'primary',
    size = 'sm',
    disabled = false,
    loading = false,
    fullWidth = false,
    type = 'button',
    onclick,
    children
  }: {
    variant?: 'primary' | 'secondary' | 'ghost' | 'destructive';
    size?: 'xs' | 'sm' | 'md' | 'lg';
    disabled?: boolean;
    loading?: boolean;
    fullWidth?: boolean;
    type?: 'button' | 'submit' | 'reset';
    onclick?: (e: MouseEvent) => void;
    children?: import('svelte').Snippet;
  } = $props();
</script>

<button
  class="dokk-btn"
  data-variant={variant}
  data-size={size}
  data-full-width={fullWidth}
  {type}
  disabled={disabled || loading}
  {onclick}
>
  {#if loading}
    <svg class="dokk-btn__spinner" viewBox="0 0 24 24" aria-hidden="true">
      <circle cx="12" cy="12" r="10" fill="none" stroke="currentColor" stroke-width="2.5" stroke-dasharray="30 70" />
    </svg>
  {/if}
  <span class="dokk-btn__content">
    {@render children?.()}
  </span>
</button>

<style>
  .dokk-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--dokk-spacing-xs);
    height: var(--dokk-controlSize-sm-height);
    padding: var(--dokk-controlSize-sm-padding-y) var(--dokk-controlSize-sm-padding-x);
    border-radius: var(--dokk-radius-md);
    border: none;
    cursor: pointer;
    font: var(--dokk-style-bodyStrong);
    transition:
      background-color var(--dokk-motion-duration-short) var(--dokk-motion-easing-standard),
      color var(--dokk-motion-duration-short) var(--dokk-motion-easing-standard),
      border-color var(--dokk-motion-duration-short) var(--dokk-motion-easing-standard);
    white-space: nowrap;
    user-select: none;
  }

  .dokk-btn:disabled {
    cursor: not-allowed;
  }

  .dokk-btn[data-full-width='true'] {
    width: 100%;
  }

  .dokk-btn[data-size='xs'] {
    height: var(--dokk-controlSize-xs-height);
    padding: var(--dokk-controlSize-xs-padding-y) var(--dokk-controlSize-xs-padding-x);
    font-size: var(--dokk-font-size-caption);
  }

  .dokk-btn[data-size='sm'] {
    height: var(--dokk-controlSize-sm-height);
    padding: var(--dokk-controlSize-sm-padding-y) var(--dokk-controlSize-sm-padding-x);
    font-size: var(--dokk-font-size-caption);
  }

  .dokk-btn[data-size='md'] {
    height: var(--dokk-controlSize-md-height);
    padding: var(--dokk-controlSize-md-padding-y) var(--dokk-controlSize-md-padding-x);
    font-size: var(--dokk-font-size-body);
  }

  .dokk-btn[data-size='lg'] {
    height: var(--dokk-controlSize-lg-height);
    padding: var(--dokk-controlSize-lg-padding-y) var(--dokk-controlSize-lg-padding-x);
    font-size: var(--dokk-font-size-body);
  }

  /* primary */
  .dokk-btn[data-variant='primary'] {
    background: var(--dokk-comp-button-primary-bg);
    color: var(--dokk-comp-button-primary-fg);
  }
  .dokk-btn[data-variant='primary']:hover:not(:disabled) {
    background: var(--dokk-comp-button-primary-hover-bg);
  }
  .dokk-btn[data-variant='primary']:active:not(:disabled) {
    background: var(--dokk-comp-button-primary-active-bg);
  }
  .dokk-btn[data-variant='primary']:disabled {
    background: var(--dokk-comp-button-primary-disabled-bg);
    color: var(--dokk-comp-button-primary-disabled-fg);
  }

  /* secondary */
  .dokk-btn[data-variant='secondary'] {
    background: var(--dokk-comp-button-secondary-bg);
    color: var(--dokk-comp-button-secondary-fg);
    border: var(--dokk-borderWidth-thin) solid var(--dokk-comp-button-secondary-border);
  }
  .dokk-btn[data-variant='secondary']:hover:not(:disabled) {
    background: var(--dokk-comp-button-secondary-hover-bg);
  }
  .dokk-btn[data-variant='secondary']:active:not(:disabled) {
    background: var(--dokk-comp-button-secondary-active-bg);
  }
  .dokk-btn[data-variant='secondary']:disabled {
    background: var(--dokk-comp-button-secondary-disabled-bg);
    color: var(--dokk-comp-button-secondary-disabled-fg);
  }

  /* ghost */
  .dokk-btn[data-variant='ghost'] {
    background: transparent;
    color: var(--dokk-comp-button-ghost-fg);
  }
  .dokk-btn[data-variant='ghost']:hover:not(:disabled) {
    background: var(--dokk-comp-button-ghost-hover-bg);
  }
  .dokk-btn[data-variant='ghost']:active:not(:disabled) {
    background: var(--dokk-comp-button-ghost-active-bg);
  }
  .dokk-btn[data-variant='ghost']:disabled {
    color: var(--dokk-comp-button-ghost-disabled-fg);
  }

  /* destructive */
  .dokk-btn[data-variant='destructive'] {
    background: var(--dokk-comp-button-destructive-bg);
    color: var(--dokk-comp-button-destructive-fg);
  }
  .dokk-btn[data-variant='destructive']:hover:not(:disabled) {
    background: var(--dokk-comp-button-destructive-hover-bg);
  }
  .dokk-btn[data-variant='destructive']:active:not(:disabled) {
    background: var(--dokk-comp-button-destructive-active-bg);
  }

  /* spinner */
  .dokk-btn__spinner {
    width: var(--dokk-iconSize-md);
    height: var(--dokk-iconSize-md);
    animation: btn-spin 0.8s linear infinite;
    flex-shrink: 0;
  }

  .dokk-btn__content {
    display: inline-flex;
    align-items: center;
    gap: var(--dokk-spacing-sm);
  }

  @keyframes btn-spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>