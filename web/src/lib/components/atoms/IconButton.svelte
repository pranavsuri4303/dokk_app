<script lang="ts">
  import Icon from './Icon.svelte';
  import type { DokkIconName } from '$lib/icons/catalog';

  let {
    icon,
    label,
    variant = 'ghost',
    size = 'sm',
    shape = 'square',
    pressed = undefined,
    disabled = false,
    loading = false,
    type = 'button',
    onclick,
    ...rest
  }: {
    icon: DokkIconName;
    label: string;
    variant?: 'primary' | 'secondary' | 'ghost' | 'destructive';
    size?: 'xs' | 'sm' | 'md' | 'lg';
    shape?: 'square' | 'circle';
    pressed?: boolean;
    disabled?: boolean;
    loading?: boolean;
    type?: 'button' | 'submit' | 'reset';
    onclick?: (e: MouseEvent) => void;
  } = $props();

  const iconSize = $derived(size === 'lg' ? 'md' : 'sm');
</script>

<button
  {...rest}
  class="dokk-icon-btn"
  data-variant={variant}
  data-size={size}
  data-shape={shape}
  data-pressed={pressed}
  {type}
  disabled={disabled || loading}
  aria-label={label}
  aria-pressed={pressed}
  aria-busy={loading}
  {onclick}
>
  {#if loading}
    <svg class="dokk-icon-btn__spinner" viewBox="0 0 24 24" aria-hidden="true">
      <circle
        cx="12"
        cy="12"
        r="10"
        fill="none"
        stroke="currentColor"
        stroke-width="2.5"
        stroke-dasharray="30 70"
      />
    </svg>
  {:else}
    <Icon name={icon} size={iconSize} />
  {/if}
</button>

<style>
  .dokk-icon-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--dokk-controlSize-sm-height);
    height: var(--dokk-controlSize-sm-height);
    padding: 0;
    border: none;
    border-radius: var(--dokk-radius-md);
    cursor: pointer;
    flex-shrink: 0;
    user-select: none;
    transition:
      background-color var(--dokk-motion-duration-short)
        var(--dokk-motion-easing-standard),
      color var(--dokk-motion-duration-short) var(--dokk-motion-easing-standard),
      border-color var(--dokk-motion-duration-short)
        var(--dokk-motion-easing-standard);
  }

  .dokk-icon-btn:disabled {
    cursor: not-allowed;
  }

  .dokk-icon-btn[data-size='xs'] {
    width: var(--dokk-controlSize-xs-height);
    height: var(--dokk-controlSize-xs-height);
  }
  .dokk-icon-btn[data-size='sm'] {
    width: var(--dokk-controlSize-sm-height);
    height: var(--dokk-controlSize-sm-height);
  }
  .dokk-icon-btn[data-size='md'] {
    width: var(--dokk-controlSize-md-height);
    height: var(--dokk-controlSize-md-height);
  }
  .dokk-icon-btn[data-size='lg'] {
    width: var(--dokk-controlSize-lg-height);
    height: var(--dokk-controlSize-lg-height);
  }

  .dokk-icon-btn[data-shape='circle'] {
    border-radius: var(--dokk-radius-pill);
  }

  .dokk-icon-btn[data-variant='primary'] {
    background: var(--dokk-comp-button-primary-bg);
    color: var(--dokk-comp-button-primary-fg);
  }
  .dokk-icon-btn[data-variant='primary']:hover:not(:disabled) {
    background: var(--dokk-comp-button-primary-hover-bg);
  }
  .dokk-icon-btn[data-variant='primary']:active:not(:disabled) {
    background: var(--dokk-comp-button-primary-active-bg);
  }
  .dokk-icon-btn[data-variant='primary']:disabled {
    background: var(--dokk-comp-button-primary-disabled-bg);
    color: var(--dokk-comp-button-primary-disabled-fg);
  }

  .dokk-icon-btn[data-variant='secondary'] {
    background: var(--dokk-comp-button-secondary-bg);
    color: var(--dokk-comp-button-secondary-fg);
    border: var(--dokk-borderWidth-thin) solid
      var(--dokk-comp-button-secondary-border);
  }
  .dokk-icon-btn[data-variant='secondary']:hover:not(:disabled) {
    background: var(--dokk-comp-button-secondary-hover-bg);
  }
  .dokk-icon-btn[data-variant='secondary']:active:not(:disabled) {
    background: var(--dokk-comp-button-secondary-active-bg);
  }
  .dokk-icon-btn[data-variant='secondary']:disabled {
    background: var(--dokk-comp-button-secondary-disabled-bg);
    color: var(--dokk-comp-button-secondary-disabled-fg);
  }

  .dokk-icon-btn[data-variant='ghost'] {
    background: transparent;
    color: var(--dokk-semantic-onSurfaceSecondary);
  }
  .dokk-icon-btn[data-variant='ghost']:hover:not(:disabled) {
    background: var(--dokk-comp-button-ghost-hover-bg);
    color: var(--dokk-semantic-onSurface);
  }
  .dokk-icon-btn[data-variant='ghost']:active:not(:disabled) {
    background: var(--dokk-comp-button-ghost-active-bg);
    color: var(--dokk-semantic-onSurface);
  }
  .dokk-icon-btn[data-variant='ghost']:disabled {
    color: var(--dokk-comp-button-ghost-disabled-fg);
  }

  .dokk-icon-btn[data-variant='destructive'] {
    background: var(--dokk-comp-button-destructive-bg);
    color: var(--dokk-comp-button-destructive-fg);
  }
  .dokk-icon-btn[data-variant='destructive']:hover:not(:disabled) {
    background: var(--dokk-comp-button-destructive-hover-bg);
  }
  .dokk-icon-btn[data-variant='destructive']:active:not(:disabled) {
    background: var(--dokk-comp-button-destructive-active-bg);
  }

  .dokk-icon-btn[data-pressed='true'][data-variant='ghost'] {
    background: var(--dokk-comp-sidebar-item-active-bg);
    color: var(--dokk-semantic-onSurface);
  }

  .dokk-icon-btn__spinner {
    width: var(--dokk-iconSize-sm);
    height: var(--dokk-iconSize-sm);
    animation: dokk-icon-btn-spin 0.8s linear infinite;
  }

  .dokk-icon-btn[data-size='lg'] .dokk-icon-btn__spinner {
    width: var(--dokk-iconSize-md);
    height: var(--dokk-iconSize-md);
  }

  @keyframes dokk-icon-btn-spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
