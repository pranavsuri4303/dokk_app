<script lang="ts">
  import type { FullAutoFill } from 'svelte/elements';

  const uid = $props.id();

  let {
    value = $bindable(''),
    placeholder = '',
    disabled = false,
    type = 'text',
    invalid = false,
    size = 'sm',
    id = '',
    name = '',
    label = '',
    ariaLabel = '',
    autocomplete,
    describedBy = '',
    oninput,
    onblur,
    onchange
  }: {
    value?: string;
    placeholder?: string;
    disabled?: boolean;
    type?: 'text' | 'email' | 'password' | 'search' | 'url' | 'number';
    invalid?: boolean;
    size?: 'xs' | 'sm' | 'md' | 'lg';
    id?: string;
    name?: string;
    label?: string;
    ariaLabel?: string;
    autocomplete?: FullAutoFill;
    describedBy?: string;
    oninput?: (e: Event) => void;
    onblur?: (e: Event) => void;
    onchange?: (e: Event) => void;
  } = $props();

  const inputId = $derived(id || uid);
  const labeled = $derived(label.length > 0);
  const filled = $derived(value.length > 0);
  const fieldPlaceholder = $derived(labeled ? placeholder || ' ' : placeholder);
</script>

<div
  class="dokk-input-wrap"
  data-invalid={invalid}
  data-disabled={disabled}
  data-size={size}
  data-labeled={labeled}
  data-filled={filled}
>
  <input
    class="dokk-input"
    id={inputId}
    {name}
    {type}
    bind:value
    placeholder={fieldPlaceholder}
    {disabled}
    {autocomplete}
    aria-label={labeled ? undefined : ariaLabel || undefined}
    aria-invalid={invalid}
    aria-describedby={describedBy || undefined}
    {oninput}
    {onblur}
    {onchange}
  />
  {#if labeled}
    <label class="dokk-input__label" for={inputId}>{label}</label>
  {/if}
</div>

<style>
  .dokk-input-wrap {
    display: flex;
    align-items: center;
    gap: var(--dokk-spacing-tight);
    width: 100%;
    height: var(--dokk-component-input-height);
    padding: 0 var(--dokk-component-input-padding-x);
    border-radius: var(--dokk-radius-lg);
    border: var(--dokk-hairline-width) solid var(--dokk-comp-input-border);
    background: var(--dokk-comp-input-bg);
    transition:
      border-color var(--dokk-motion-duration-short)
        var(--dokk-motion-easing-standard),
      box-shadow var(--dokk-motion-duration-short)
        var(--dokk-motion-easing-standard);
  }

  .dokk-input-wrap[data-size='xs'] {
    height: var(--dokk-controlSize-xs-height);
    padding: 0 var(--dokk-controlSize-xs-padding-x);
    border-radius: var(--dokk-radius-md);
  }

  .dokk-input-wrap[data-size='sm'] {
    height: var(--dokk-component-input-height);
    padding: 0 var(--dokk-component-input-padding-x);
  }

  .dokk-input-wrap[data-size='md'] {
    height: var(--dokk-controlSize-md-height);
    padding: 0 var(--dokk-controlSize-md-padding-x);
  }

  .dokk-input-wrap[data-size='lg'] {
    height: var(--dokk-controlSize-lg-height);
    padding: 0 var(--dokk-controlSize-lg-padding-x);
  }

  .dokk-input-wrap[data-labeled='true'] {
    position: relative;
    align-items: flex-end;
    height: auto;
    min-height: calc(var(--dokk-spacing-xxl) + var(--dokk-spacing-md));
    padding: var(--dokk-spacing-lg) var(--dokk-spacing-md)
      var(--dokk-spacing-xs);
    border-radius: var(--dokk-radius-lg);
  }

  .dokk-input-wrap:focus-within {
    border-color: var(--dokk-semantic-focusRing);
    box-shadow: 0 0 0 var(--dokk-borderWidth-focusRing)
      color-mix(in srgb, var(--dokk-semantic-focusRing) 25%, transparent);
  }

  .dokk-input-wrap[data-invalid='true'] {
    border-color: var(--dokk-semantic-onStatusDanger);
  }

  .dokk-input-wrap[data-invalid='true']:focus-within {
    border-color: var(--dokk-semantic-onStatusDanger);
    box-shadow: 0 0 0 var(--dokk-borderWidth-focusRing)
      color-mix(in srgb, var(--dokk-semantic-onStatusDanger) 25%, transparent);
  }

  .dokk-input-wrap[data-disabled='true'] {
    opacity: var(--dokk-opacity-disabled);
    cursor: not-allowed;
  }

  .dokk-input {
    width: 100%;
    height: 100%;
    border: none;
    outline: none;
    background: transparent;
    color: var(--dokk-comp-input-fg);
    font: var(--dokk-style-body);
  }

  .dokk-input-wrap[data-labeled='true'] .dokk-input {
    height: auto;
  }

  .dokk-input::placeholder {
    color: var(--dokk-comp-input-placeholder-fg);
  }

  .dokk-input-wrap[data-labeled='true'] .dokk-input::placeholder {
    color: transparent;
  }

  .dokk-input-wrap[data-labeled='true']:focus-within .dokk-input::placeholder {
    color: var(--dokk-comp-input-placeholder-fg);
  }

  .dokk-input:disabled {
    cursor: not-allowed;
  }

  .dokk-input__label {
    position: absolute;
    left: var(--dokk-spacing-md);
    top: 50%;
    transform: translateY(-50%);
    font: var(--dokk-style-body);
    color: var(--dokk-comp-input-placeholder-fg);
    pointer-events: none;
    transition:
      top var(--dokk-motion-duration-short) var(--dokk-motion-easing-standard),
      transform var(--dokk-motion-duration-short)
        var(--dokk-motion-easing-standard),
      color var(--dokk-motion-duration-short) var(--dokk-motion-easing-standard),
      font-size var(--dokk-motion-duration-short)
        var(--dokk-motion-easing-standard);
  }

  .dokk-input-wrap[data-labeled='true']:focus-within .dokk-input__label,
  .dokk-input-wrap[data-labeled='true'][data-filled='true'] .dokk-input__label {
    top: var(--dokk-spacing-xs);
    transform: none;
    font: var(--dokk-style-caption);
    color: var(--dokk-semantic-onSurfaceMuted);
  }

  .dokk-input-wrap[data-invalid='true'] .dokk-input__label {
    color: var(--dokk-semantic-onStatusDanger);
  }

  @media (pointer: coarse) {
    .dokk-input {
      font-size: var(--dokk-font-size-bodyLarge);
    }
  }
</style>
