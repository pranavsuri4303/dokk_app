<script lang="ts">
  import type { FullAutoFill } from 'svelte/elements';

  let {
    value = $bindable(''),
    placeholder = '',
    disabled = false,
    type = 'text',
    invalid = false,
    id = '',
    name = '',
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
    id?: string;
    name?: string;
    ariaLabel?: string;
    autocomplete?: FullAutoFill;
    describedBy?: string;
    oninput?: (e: Event) => void;
    onblur?: (e: Event) => void;
    onchange?: (e: Event) => void;
  } = $props();
</script>

<div class="dokk-input-wrap" data-invalid={invalid} data-disabled={disabled}>
  <input
    class="dokk-input"
    {id}
    {name}
    {type}
    bind:value
    {placeholder}
    {disabled}
    {autocomplete}
    aria-label={ariaLabel || undefined}
    aria-invalid={invalid}
    aria-describedby={describedBy || undefined}
    oninput={oninput}
    onblur={onblur}
    onchange={onchange}
  />
</div>

<style>
  .dokk-input-wrap {
    display: flex;
    align-items: center;
    height: var(--dokk-component-input-height);
    padding: 0 var(--dokk-component-input-padding-x);
    border-radius: var(--dokk-radius-md);
    border: var(--dokk-borderWidth-thin) solid var(--dokk-comp-input-border);
    background: var(--dokk-comp-input-bg);
    transition:
      border-color var(--dokk-motion-duration-short) var(--dokk-motion-easing-standard),
      box-shadow var(--dokk-motion-duration-short) var(--dokk-motion-easing-standard);
  }

  .dokk-input-wrap:focus-within {
    border-color: var(--dokk-comp-input-focus-border);
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--dokk-comp-input-focus-border) 25%, transparent);
  }

  .dokk-input-wrap[data-invalid='true'] {
    border-color: var(--dokk-color-danger-400);
  }

  .dokk-input-wrap[data-invalid='true']:focus-within {
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--dokk-color-danger-400) 25%, transparent);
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

  .dokk-input::placeholder {
    color: var(--dokk-comp-input-placeholder-fg);
  }

  .dokk-input:disabled {
    cursor: not-allowed;
  }
</style>