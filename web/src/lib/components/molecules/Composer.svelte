<script lang="ts">
  import Input from '../atoms/Input.svelte';
  import Button from '../atoms/Button.svelte';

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

  function handleSubmit(event: SubmitEvent) {
    event.preventDefault();
    if (streaming || disabled) return;
    const text = draft.trim();
    if (!text) return;
    draft = '';
    onsend(text);
  }
</script>

<form class="dokk-composer" aria-label="Message composer" onsubmit={handleSubmit}>
  <div class="dokk-composer__field">
    <label class="sr-only" for="dokk-composer-input">Message</label>
    <Input
      id="dokk-composer-input"
      bind:value={draft}
      {placeholder}
      disabled={disabled || streaming}
    />
  </div>
  {#if streaming}
    <Button variant="secondary" onclick={onstop}>Stop</Button>
  {:else}
    <Button type="submit" disabled={disabled || !draft.trim()}>Send</Button>
  {/if}
</form>

<style>
  .dokk-composer {
    display: flex;
    align-items: center;
    gap: var(--dokk-spacing-sm);
    padding: var(--dokk-spacing-lg) var(--dokk-spacing-xl);
    border-top: var(--dokk-borderWidth-thin) solid var(--dokk-semantic-surfaceContainerHigh);
    background: var(--dokk-semantic-background);
  }

  .dokk-composer__field {
    flex: 1;
    min-width: 0;
  }
</style>
