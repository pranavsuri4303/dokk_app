<script lang="ts">
  const uid = $props.id();

  let {
    value = $bindable(''),
    placeholder = '',
    disabled = false,
    invalid = false,
    size = 'sm',
    id = '',
    name = '',
    label = '',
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
    label?: string;
    ariaLabel?: string;
    rows?: number;
    oninput?: (e: Event) => void;
    onblur?: (e: Event) => void;
    onkeydown?: (e: KeyboardEvent) => void;
  } = $props();

  const inputId = $derived(id || uid);
  const labeled = $derived(label.length > 0);
  const filled = $derived(value.length > 0);
  const fieldPlaceholder = $derived(labeled ? placeholder || ' ' : placeholder);
</script>

<div
  class="dokk-textarea-wrap"
  data-invalid={invalid}
  data-disabled={disabled}
  data-size={size}
  data-labeled={labeled}
  data-filled={filled}
>
  <textarea
    class="dokk-textarea"
    id={inputId}
    {name}
    bind:value
    placeholder={fieldPlaceholder}
    {disabled}
    {rows}
    aria-label={labeled ? undefined : ariaLabel || undefined}
    aria-invalid={invalid}
    {oninput}
    {onblur}
    {onkeydown}
  ></textarea>
  {#if labeled}
    <label class="dokk-textarea__label" for={inputId}>{label}</label>
  {/if}
</div>

<style>
  .dokk-textarea-wrap {
    display: flex;
    width: 100%;
    min-height: calc(var(--dokk-component-input-height) * 2);
    padding: var(--dokk-spacing-hair) var(--dokk-component-input-padding-x);
    border-radius: var(--dokk-radius-lg);
    border: var(--dokk-hairline-width) solid var(--dokk-comp-input-border);
    background: var(--dokk-comp-input-bg);
    transition:
      border-color var(--dokk-motion-duration-short)
        var(--dokk-motion-easing-standard),
      box-shadow var(--dokk-motion-duration-short)
        var(--dokk-motion-easing-standard);
  }

  .dokk-textarea-wrap[data-size='xs'] {
    padding: var(--dokk-controlSize-xs-padding-y)
      var(--dokk-controlSize-xs-padding-x);
  }

  .dokk-textarea-wrap[data-size='md'] {
    padding: var(--dokk-spacing-hair) var(--dokk-controlSize-md-padding-x);
  }

  .dokk-textarea-wrap[data-size='lg'] {
    padding: var(--dokk-spacing-tight) var(--dokk-controlSize-lg-padding-x);
  }

  .dokk-textarea-wrap[data-labeled='true'] {
    position: relative;
    min-height: calc(var(--dokk-spacing-xxl) * 2 + var(--dokk-spacing-md));
    padding: var(--dokk-spacing-lg) var(--dokk-spacing-md)
      var(--dokk-spacing-sm);
    border-radius: var(--dokk-radius-lg);
  }

  .dokk-textarea-wrap:focus-within {
    border-color: var(--dokk-semantic-focusRing);
    box-shadow: 0 0 0 var(--dokk-borderWidth-focusRing)
      color-mix(in srgb, var(--dokk-semantic-focusRing) 25%, transparent);
  }

  .dokk-textarea-wrap[data-invalid='true'] {
    border-color: var(--dokk-semantic-onStatusDanger);
  }

  .dokk-textarea-wrap[data-invalid='true']:focus-within {
    border-color: var(--dokk-semantic-onStatusDanger);
    box-shadow: 0 0 0 var(--dokk-borderWidth-focusRing)
      color-mix(in srgb, var(--dokk-semantic-onStatusDanger) 25%, transparent);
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
    line-height: var(--dokk-lineHeight-bodyRelaxed);
  }

  .dokk-textarea::placeholder {
    color: var(--dokk-comp-input-placeholder-fg);
  }

  .dokk-textarea-wrap[data-labeled='true'] .dokk-textarea::placeholder {
    color: transparent;
  }

  .dokk-textarea-wrap[data-labeled='true']:focus-within
    .dokk-textarea::placeholder {
    color: var(--dokk-comp-input-placeholder-fg);
  }

  .dokk-textarea:disabled {
    cursor: not-allowed;
  }

  .dokk-textarea__label {
    position: absolute;
    left: var(--dokk-spacing-md);
    top: var(--dokk-spacing-md);
    font: var(--dokk-style-body);
    color: var(--dokk-comp-input-placeholder-fg);
    pointer-events: none;
    transition:
      top var(--dokk-motion-duration-short) var(--dokk-motion-easing-standard),
      color var(--dokk-motion-duration-short) var(--dokk-motion-easing-standard),
      font-size var(--dokk-motion-duration-short)
        var(--dokk-motion-easing-standard);
  }

  .dokk-textarea-wrap[data-labeled='true']:focus-within .dokk-textarea__label,
  .dokk-textarea-wrap[data-labeled='true'][data-filled='true']
    .dokk-textarea__label {
    top: var(--dokk-spacing-xs);
    font: var(--dokk-style-caption);
    color: var(--dokk-semantic-onSurfaceMuted);
  }

  .dokk-textarea-wrap[data-invalid='true'] .dokk-textarea__label {
    color: var(--dokk-semantic-onStatusDanger);
  }

  @media (pointer: coarse) {
    .dokk-textarea {
      font-size: var(--dokk-font-size-bodyLarge);
    }
  }
</style>
