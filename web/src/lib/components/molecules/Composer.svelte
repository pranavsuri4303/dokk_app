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

  function submit() {
    if (streaming || disabled) return;
    const text = draft.trim();
    if (!text) return;
    draft = '';
    onsend(text);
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
</style>
