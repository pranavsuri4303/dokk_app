<script lang="ts">
  let {
    value = $bindable(''),
    placeholder = '',
    disabled = false,
    invalid = false,
    size = 'sm',
    id = '',
    name = '',
    ariaLabel = '',
    rows = 3,
    oninput,
    onblur,
    onkeydown
  }: {
    value?: string;
    placeholder?: string;
    disabled?: boolean;
    invalid?: boolean;
    size?: 'xs' | 'sm' | 'md' | 'lg';
    id?: string;
    name?: string;
    ariaLabel?: string;
    rows?: number;
    oninput?: (e: Event) => void;
    onblur?: (e: Event) => void;
    onkeydown?: (e: KeyboardEvent) => void;
  } = $props();
</script>

<div
  class="dokk-textarea-wrap"
  data-invalid={invalid}
  data-disabled={disabled}
  data-size={size}
>
  <textarea
    class="dokk-textarea"
    {id}
    {name}
    bind:value
    {placeholder}
    {disabled}
    {rows}
    aria-label={ariaLabel || undefined}
    aria-invalid={invalid}
    oninput={oninput}
    onblur={onblur}
    onkeydown={onkeydown}
  ></textarea>
</div>

<style>
  .dokk-textarea-wrap {
    display: flex;
    width: 100%;
    min-height: calc(var(--dokk-controlSize-sm-height) * 2);
    padding: var(--dokk-controlSize-sm-padding-y) var(--dokk-controlSize-sm-padding-x);
    border-radius: var(--dokk-radius-md);
    border: var(--dokk-borderWidth-thin) solid var(--dokk-comp-input-border);
    background: var(--dokk-comp-input-bg);
    transition:
      border-color var(--dokk-motion-duration-short) var(--dokk-motion-easing-standard),
      box-shadow var(--dokk-motion-duration-short) var(--dokk-motion-easing-standard);
  }

  .dokk-textarea-wrap[data-size='xs'] {
    padding: var(--dokk-controlSize-xs-padding-y) var(--dokk-controlSize-xs-padding-x);
  }

  .dokk-textarea-wrap[data-size='md'] {
    padding: var(--dokk-controlSize-md-padding-y) var(--dokk-controlSize-md-padding-x);
  }

  .dokk-textarea-wrap[data-size='lg'] {
    padding: var(--dokk-controlSize-lg-padding-y) var(--dokk-controlSize-lg-padding-x);
  }

  .dokk-textarea-wrap:focus-within {
    border-color: var(--dokk-comp-input-focus-border);
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--dokk-comp-input-focus-border) 25%, transparent);
  }

  .dokk-textarea-wrap[data-invalid='true'] {
    border-color: var(--dokk-color-danger-400);
  }

  .dokk-textarea-wrap[data-disabled='true'] {
    opacity: var(--dokk-opacity-disabled);
    cursor: not-allowed;
  }

  .dokk-textarea {
    width: 100%;
    min-height: 100%;
    border: none;
    outline: none;
    resize: vertical;
    background: transparent;
    color: var(--dokk-comp-input-fg);
    font: var(--dokk-style-body);
    line-height: var(--dokk-lineHeight-body);
  }

  .dokk-textarea::placeholder {
    color: var(--dokk-comp-input-placeholder-fg);
  }

  .dokk-textarea:disabled {
    cursor: not-allowed;
  }
</style>
