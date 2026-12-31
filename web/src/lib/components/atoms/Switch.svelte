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
    opacity: var(--dokk-opacity-disabledStrong);
  }

  .dokk-switch :global(.dokk-switch__control) {
    position: relative;
    box-sizing: border-box;
    width: var(--dokk-component-switch-width);
    height: var(--dokk-component-switch-height);
    padding: var(--dokk-component-switch-padding);
    border: none;
    border-radius: var(--dokk-radius-pill);
    corner-shape: var(--dokk-cornerShape-round);
    background: var(--dokk-comp-switch-track);
    cursor: pointer;
    transition: background-color var(--dokk-motion-duration-short)
      var(--dokk-motion-easing-standard);
  }

  .dokk-switch :global(.dokk-switch__control:focus-visible) {
    outline: var(--dokk-borderWidth-focusRing) solid var(--dokk-semantic-focusRing);
    outline-offset: var(--dokk-spacing-xxxs);
  }

  .dokk-switch :global(.dokk-switch__control[data-state='checked']) {
    background: var(--dokk-comp-switch-track-on);
  }

  .dokk-switch :global(.dokk-switch__thumb) {
    display: block;
    width: var(--dokk-component-switch-thumb);
    height: var(--dokk-component-switch-thumb);
    border-radius: var(--dokk-radius-pill);
    corner-shape: var(--dokk-cornerShape-round);
    background: var(--dokk-comp-switch-thumb);
    transform: translateX(0);
    transition: transform var(--dokk-motion-duration-short)
      var(--dokk-motion-easing-standard);
  }

  .dokk-switch
    :global(.dokk-switch__control[data-state='checked'] .dokk-switch__thumb) {
    transform: translateX(var(--dokk-component-switch-travel));
  }
</style>
