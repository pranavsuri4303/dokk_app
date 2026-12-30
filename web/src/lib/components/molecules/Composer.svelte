<script lang="ts">
  import Textarea from '../atoms/Textarea.svelte';
  import IconButton from '../atoms/IconButton.svelte';

  let {
    disabled = false,
    streaming = false,
    placeholder = 'Message Dokk…',
    onsend,
    onstop
  }: {
    disabled?: boolean;
    streaming?: boolean;
    placeholder?: string;
    onsend: (text: string) => void;
    onstop: () => void;
  } = $props();

  let draft = $state('');

  function textarea(): HTMLTextAreaElement | null {
    if (typeof document === 'undefined') return null;
    return document.getElementById('dokk-composer-input') as HTMLTextAreaElement | null;
  }

  function autoGrow() {
    const el = textarea();
    if (!el) return;
    el.style.height = 'auto';
    el.style.height = `${Math.min(el.scrollHeight, 200)}px`;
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
      rows={2}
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
    padding: var(--dokk-spacing-md) var(--dokk-spacing-xl)
      var(--dokk-spacing-lg);
    background: var(--dokk-semantic-background);
  }

  .dokk-composer__shell {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-sm);
    max-width: var(--dokk-layout-content-maxWidth);
    margin: 0 auto;
    padding: var(--dokk-spacing-sm);
    border-radius: var(--dokk-radius-lg);
    border: var(--dokk-borderWidth-thin) solid
      var(--dokk-semantic-surfaceContainerHigh);
    background: var(--dokk-semantic-surface);
  }

  .dokk-composer__shell :global(.dokk-textarea-wrap) {
    border: none;
    background: transparent;
    min-height: 0;
    padding: var(--dokk-spacing-xs) var(--dokk-spacing-sm);
    box-shadow: none;
  }

  .dokk-composer__shell :global(.dokk-textarea) {
    resize: none;
  }

  .dokk-composer__actions {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--dokk-spacing-sm);
  }

  .dokk-composer__hint {
    margin: var(--dokk-spacing-xs) auto 0;
    max-width: var(--dokk-layout-content-maxWidth);
    font: var(--dokk-style-caption);
    color: var(--dokk-semantic-onSurfaceMuted);
    text-align: right;
  }
</style>
