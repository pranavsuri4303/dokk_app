<script lang="ts">
  import Spinner from './Spinner.svelte';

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
  aria-busy={loading}
  {onclick}
>
  {#if loading}
    <Spinner size="sm" />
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
    font: var(--dokk-style-small);
    transition:
      background-color var(--dokk-motion-duration-short) var(--dokk-motion-easing-standard),
      color var(--dokk-motion-duration-short) var(--dokk-motion-easing-standard),
      border-color var(--dokk-motion-duration-short) var(--dokk-motion-easing-standard);
    white-space: nowrap;
    user-select: none;
  }

  .dokk-btn:disabled {
    cursor: not-allowed;
    opacity: var(--dokk-opacity-disabled);
  }

  .dokk-btn[data-full-width='true'] {
    width: 100%;
  }

  .dokk-btn[data-size='xs'] {
    height: var(--dokk-controlSize-xs-height);
    padding: var(--dokk-controlSize-xs-padding-y) var(--dokk-controlSize-xs-padding-x);
    font: var(--dokk-style-caption);
    border-radius: var(--dokk-radius-sm);
  }

  .dokk-btn[data-size='sm'] {
    height: var(--dokk-controlSize-sm-height);
    padding: var(--dokk-controlSize-sm-padding-y) var(--dokk-controlSize-sm-padding-x);
    font: var(--dokk-style-small);
    border-radius: var(--dokk-radius-md);
  }

  .dokk-btn[data-size='md'] {
    height: var(--dokk-controlSize-md-height);
    padding: var(--dokk-controlSize-md-padding-y) var(--dokk-controlSize-md-padding-x);
    font: var(--dokk-style-body);
    border-radius: var(--dokk-radius-lg);
  }

  .dokk-btn[data-size='lg'] {
    height: var(--dokk-controlSize-lg-height);
    padding: var(--dokk-controlSize-lg-padding-y) var(--dokk-controlSize-lg-padding-x);
    font: var(--dokk-style-body);
    border-radius: var(--dokk-radius-lg);
  }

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

  .dokk-btn[data-variant='secondary'] {
    background: var(--dokk-comp-button-secondary-bg);
    color: var(--dokk-comp-button-secondary-fg);
    border: var(--dokk-hairline-width) solid transparent;
    box-shadow: inset 0 0 0 var(--dokk-hairline-width)
      var(--dokk-comp-button-secondary-border);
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

  .dokk-btn[data-variant='ghost'] {
    background: var(--dokk-comp-button-ghost-bg);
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

  .dokk-btn__content {
    display: inline-flex;
    align-items: center;
    gap: var(--dokk-spacing-xs);
  }
</style>
