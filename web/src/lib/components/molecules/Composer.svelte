<script lang="ts">
  import Textarea from '../atoms/Textarea.svelte';
  import IconButton from '../atoms/IconButton.svelte';

  let {
    disabled = false,
    streaming = false,
    hero = false,
    placeholder = 'Message Dokk…',
    onsend,
    onstop
  }: {
    disabled?: boolean;
    streaming?: boolean;
    hero?: boolean;
    placeholder?: string;
    onsend: (text: string) => void;
    onstop: () => void;
  } = $props();

  let draft = $state('');

  function textarea(): HTMLTextAreaElement | null {
    if (typeof document === 'undefined') return null;
    return document.getElementById(
      'dokk-composer-input'
    ) as HTMLTextAreaElement | null;
  }

  function autoGrow() {
    const el = textarea();
    if (!el) return;
    el.style.height = 'auto';
    el.style.height = `${el.scrollHeight}px`;
  }

  function resetHeight() {
    const el = textarea();
    if (!el) return;
    el.style.height = '';
  }

  function submit() {
    if (streaming || disabled) return;
    const text = draft.trim();
    if (!text) return;
    draft = '';
    resetHeight();
    onsend(text);
  }

  function handleInput() {
    autoGrow();
  }

  function handleSubmit(event: SubmitEvent) {
    event.preventDefault();
    submit();
  }

  function handleKeydown(event: KeyboardEvent) {
    if (event.key === 'Enter' && !event.shiftKey) {
      event.preventDefault();
      submit();
    }
  }
</script>

<form
  class="dokk-composer"
  data-hero={hero}
  aria-label="Message composer"
  onsubmit={handleSubmit}
>
  <div class="dokk-composer__shell">
    <label class="sr-only" for="dokk-composer-input">Message</label>
    <Textarea
      id="dokk-composer-input"
      bind:value={draft}
      {placeholder}
      disabled={disabled || streaming}
      rows={hero ? 2 : 1}
      oninput={handleInput}
      onkeydown={handleKeydown}
    />
    <div class="dokk-composer__actions">
      {#if streaming}
        <IconButton
          icon="stop"
          label="Stop"
          variant="secondary"
          size="lg"
          shape="circle"
          onclick={onstop}
        />
      {:else}
        <IconButton
          type="submit"
          icon="send"
          label="Send"
          variant="primary"
          size="lg"
          shape="circle"
          disabled={disabled || !draft.trim()}
        />
      {/if}
    </div>
  </div>
  <p class="dokk-composer__hint">Enter to send · Shift+Enter for a new line</p>
</form>

<style>
  .dokk-composer {
    padding: 0 var(--dokk-layout-composer-sideClearance)
      var(--dokk-layout-composer-dockInset);
    background: var(--dokk-semantic-background);
  }

  .dokk-composer[data-hero='true'] {
    padding-bottom: 0;
  }

  .dokk-composer__shell {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-component-composer-gap);
    max-width: calc(
      var(--dokk-layout-content-maxWidth) + var(--dokk-layout-composer-cardExtra)
    );
    margin: 0 auto;
    padding-top: var(--dokk-component-composer-pad-top);
    border-radius: var(--dokk-radius-panel);
    border: var(--dokk-hairline-width) solid
      var(--dokk-semantic-surfaceContainerHigh);
    background: var(--dokk-semantic-surfaceRaised);
    box-shadow: var(--dokk-elevation-shadow-level1);
    font: var(--dokk-style-markdownBase);
    line-height: var(--dokk-lineHeight-bodyWide);
  }

  .dokk-composer__shell :global(.dokk-textarea-wrap) {
    border: none;
    background: transparent;
    min-height: var(--dokk-component-composer-draft-min-docked);
    max-height: var(--dokk-layout-composer-textMaxHeight);
    padding: var(--dokk-spacing-xs) var(--dokk-spacing-sm) 0
      var(--dokk-spacing-mdPlus);
    box-shadow: none;
    overflow: hidden;
  }

  .dokk-composer[data-hero='true']
    .dokk-composer__shell
    :global(.dokk-textarea-wrap) {
    min-height: var(--dokk-component-composer-draft-min-hero);
  }

  .dokk-composer__shell :global(.dokk-textarea-wrap:focus-within) {
    border: none;
    box-shadow: none;
  }

  .dokk-composer__shell :global(.dokk-textarea) {
    resize: none;
    max-height: var(--dokk-layout-composer-textMaxHeight);
    overflow-y: auto;
    font: var(--dokk-style-markdownBase);
    line-height: var(--dokk-lineHeight-bodyWide);
    caret-color: var(--dokk-semantic-accent);
  }

  .dokk-composer__actions {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--dokk-component-composer-gap);
    padding: var(--dokk-spacing-xs) var(--dokk-spacing-sm)
      var(--dokk-spacing-sm);
  }

  .dokk-composer__actions :global(.dokk-icon-btn) {
    width: var(--dokk-component-composer-send);
    height: var(--dokk-component-composer-send);
  }

  .dokk-composer__hint {
    margin: var(--dokk-spacing-xs) auto 0;
    max-width: calc(
      var(--dokk-layout-content-maxWidth) + var(--dokk-layout-composer-cardExtra)
    );
    font: var(--dokk-style-caption);
    color: var(--dokk-semantic-onSurfaceMuted);
    text-align: right;
  }

  @media (pointer: coarse) {
    .dokk-composer__shell,
    .dokk-composer__shell :global(.dokk-textarea) {
      font-size: var(--dokk-font-size-bodyLarge);
    }
  }
</style>
