<script lang="ts">
  import { Switch } from 'bits-ui';

  let {
    checked = $bindable(false),
    disabled = false,
    id = '',
    label = ''
  }: {
    checked?: boolean;
    disabled?: boolean;
    id?: string;
    label?: string;
  } = $props();
</script>

<label class="dokk-switch" data-disabled={disabled}>
  <Switch.Root
    class="dokk-switch__control"
    bind:checked
    {disabled}
    {id}
    aria-label={label || undefined}
  >
    <Switch.Thumb class="dokk-switch__thumb" />
  </Switch.Root>
  {#if label}
    <span class="dokk-switch__label">{label}</span>
  {/if}
</label>

<style>
  .dokk-switch {
    display: inline-flex;
    align-items: center;
    gap: var(--dokk-spacing-sm);
    cursor: pointer;
    color: var(--dokk-semantic-onSurface);
    font: var(--dokk-style-body);
  }

  .dokk-switch[data-disabled='true'] {
    cursor: not-allowed;
    color: var(--dokk-semantic-onSurfaceMuted);
  }

  .dokk-switch[data-disabled='true'] :global(.dokk-switch__control) {
    opacity: var(--dokk-opacity-disabled);
  }

  .dokk-switch :global(.dokk-switch__control) {
    position: relative;
    width: 32px;
    height: 18px;
    padding: 0;
    border: none;
    border-radius: var(--dokk-radius-pill);
    background: var(--dokk-semantic-surfaceContainerHighest);
    cursor: pointer;
    transition: background-color var(--dokk-motion-duration-short) var(--dokk-motion-easing-standard);
  }

  .dokk-switch :global(.dokk-switch__control[data-state='checked']) {
    background: var(--dokk-semantic-accent);
  }

  .dokk-switch :global(.dokk-switch__thumb) {
    display: block;
    width: 14px;
    height: 14px;
    border-radius: var(--dokk-radius-pill);
    background: var(--dokk-semantic-onSurface);
    transform: translateX(2px);
    transition: transform var(--dokk-motion-duration-short) var(--dokk-motion-easing-standard);
  }

  .dokk-switch :global(.dokk-switch__control[data-state='checked'] .dokk-switch__thumb) {
    transform: translateX(16px);
    background: var(--dokk-semantic-onAccent);
  }
</style>
