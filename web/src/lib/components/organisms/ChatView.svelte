<script lang="ts">
  import Button from '../atoms/Button.svelte';
  import Icon from '../atoms/Icon.svelte';
  import Spinner from '../atoms/Spinner.svelte';
  import ChatBubble from '../molecules/ChatBubble.svelte';
  import Composer from '../molecules/Composer.svelte';
  import EmptyState from '../molecules/EmptyState.svelte';
  import type { AppMessage, ModelSummary } from '$lib/api/types';

  type ChatViewStatus = 'ready' | 'loading' | 'error';

  let {
    title,
    messages,
    status,
    error,
    streaming,
    models,
    selectedModelId,
    modelsLoading = false,
    modelsError = null,
    onmodelchange,
    onsend,
    onstop,
    onretry,
    onretrymodels
  }: {
    title: string;
    messages: AppMessage[];
    status: ChatViewStatus;
    error: string | null;
    streaming: boolean;
    models: ModelSummary[];
    selectedModelId: string;
    modelsLoading?: boolean;
    modelsError?: string | null;
    onmodelchange: (id: string) => void;
    onsend: (text: string) => void;
    onstop: () => void;
    onretry: () => void;
    onretrymodels?: () => void;
  } = $props();

  let scrollContainer: HTMLDivElement | undefined = $state();

  $effect(() => {
    // Follow the newest message while a reply streams in.
    if (messages.length === 0 && !streaming) return;
    const container = scrollContainer;
    if (!container) return;
    container.scrollTo({ top: container.scrollHeight });
  });

  function bubbleRole(role: AppMessage['role']): 'user' | 'assistant' | 'tool' | 'citation' {
    return role === 'user' || role === 'tool' || role === 'citation' ? role : 'assistant';
  }

  function speaker(role: AppMessage['role']): string {
    switch (role) {
      case 'user':
        return 'You';
      case 'tool':
        return 'Tool';
      case 'citation':
        return 'Source';
      default:
        return 'Dokk';
    }
  }

  function handleModelChange(event: Event) {
    const target = event.currentTarget as HTMLSelectElement;
    onmodelchange(target.value);
  }
</script>

<section class="dokk-chat" aria-labelledby="dokk-chat-title">
  <header class="dokk-chat__header">
    <h1 id="dokk-chat-title" class="dokk-chat__title">{title || 'New chat'}</h1>
    <div class="dokk-chat__model">
      {#if modelsError}
        <span class="dokk-chat__model-error" role="alert">Models unavailable</span>
        {#if onretrymodels}
          <Button variant="ghost" size="sm" onclick={onretrymodels}>Retry</Button>
        {/if}
      {:else if modelsLoading && models.length === 0}
        <Spinner size="sm" />
        <span class="sr-only">Loading models</span>
      {:else}
        <label class="dokk-chat__model-label" for="dokk-model-select">Model</label>
        <select
          id="dokk-model-select"
          class="dokk-chat__select"
          value={selectedModelId}
          onchange={handleModelChange}
          disabled={streaming || models.length === 0}
        >
          {#each models as model (model.id)}
            <option value={model.id}>{model.name || model.id}</option>
          {/each}
        </select>
      {/if}
    </div>
  </header>

  <div class="dokk-chat__body" bind:this={scrollContainer}>
    {#if status === 'loading'}
      <div class="dokk-chat__state" role="status">
        <Spinner size="lg" />
        <span>Loading conversation…</span>
      </div>
    {:else if status === 'error'}
      <div class="dokk-chat__state" role="alert">
        <Icon name="alert" size="lg" />
        <p class="dokk-chat__error-text">{error ?? 'Could not load this conversation.'}</p>
        <Button variant="secondary" onclick={onretry}>Retry</Button>
      </div>
    {:else if messages.length === 0}
      <EmptyState
        icon="chat"
        title="Start a conversation"
        description="Send a message below. Tools, retrieval, and subagents run on the server."
      />
    {:else}
      <ol class="dokk-chat__messages" aria-label="Messages">
        {#each messages as message (message.id)}
          <li class="dokk-chat__message">
            <span class="sr-only">{speaker(message.role)}:</span>
            <ChatBubble role={bubbleRole(message.role)}>
              {#if message.content}
                {message.content}
              {:else if !message.done}
                <span class="dokk-chat__thinking" role="status">
                  <Spinner size="sm" />
                  <span>Thinking…</span>
                </span>
              {/if}
            </ChatBubble>
          </li>
        {/each}
      </ol>
    {/if}
    {#if error && status === 'ready'}
      <div class="dokk-chat__alert" role="alert">
        <Icon name="alert" size="sm" />
        <span>{error}</span>
      </div>
    {/if}
  </div>

  <Composer
    disabled={status !== 'ready' || !selectedModelId}
    {streaming}
    {onsend}
    {onstop}
  />
</section>

<style>
  .dokk-chat {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 0;
    height: 100%;
  }

  .dokk-chat__header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dokk-spacing-md);
    padding: var(--dokk-spacing-md) var(--dokk-spacing-xl);
    border-bottom: var(--dokk-borderWidth-thin) solid var(--dokk-semantic-surfaceContainerHigh);
  }

  .dokk-chat__title {
    margin: 0;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font: var(--dokk-style-headline);
    color: var(--dokk-semantic-onSurface);
  }

  .dokk-chat__model {
    display: flex;
    align-items: center;
    gap: var(--dokk-spacing-sm);
    flex-shrink: 0;
  }

  .dokk-chat__model-label {
    font: var(--dokk-style-caption);
    color: var(--dokk-semantic-onSurfaceSecondary);
  }

  .dokk-chat__model-error {
    font: var(--dokk-style-caption);
    color: var(--dokk-color-danger-400);
  }

  .dokk-chat__select {
    height: var(--dokk-component-input-height);
    max-width: 200px;
    padding: 0 var(--dokk-spacing-sm);
    border-radius: var(--dokk-radius-md);
    border: var(--dokk-borderWidth-thin) solid var(--dokk-comp-input-border);
    background: var(--dokk-comp-input-bg);
    color: var(--dokk-comp-input-fg);
    font: var(--dokk-style-body);
  }

  .dokk-chat__body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: var(--dokk-spacing-lg) var(--dokk-spacing-xl);
  }

  .dokk-chat__messages {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-md);
    list-style: none;
    margin: 0 auto;
    padding: 0;
    max-width: var(--dokk-layout-content-maxWidth);
    width: 100%;
  }

  .dokk-chat__message {
    display: flex;
    flex-direction: column;
  }

  .dokk-chat__message :global(.dokk-chat-bubble__content) {
    white-space: pre-wrap;
  }

  .dokk-chat__thinking {
    display: inline-flex;
    align-items: center;
    gap: var(--dokk-spacing-sm);
    color: var(--dokk-semantic-onSurfaceSecondary);
  }

  .dokk-chat__state {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--dokk-spacing-md);
    padding: var(--dokk-spacing-xxl) var(--dokk-spacing-xl);
    font: var(--dokk-style-body);
    color: var(--dokk-semantic-onSurfaceSecondary);
    text-align: center;
  }

  .dokk-chat__error-text {
    margin: 0;
    color: var(--dokk-semantic-onSurface);
  }

  .dokk-chat__alert {
    display: flex;
    align-items: center;
    gap: var(--dokk-spacing-sm);
    margin: var(--dokk-spacing-md) auto 0;
    max-width: var(--dokk-layout-content-maxWidth);
    padding: var(--dokk-spacing-md);
    border-radius: var(--dokk-radius-md);
    border-left: var(--dokk-borderWidth-thick) solid var(--dokk-color-danger-400);
    background: var(--dokk-semantic-surfaceContainerHigh);
    color: var(--dokk-semantic-onSurface);
    font: var(--dokk-style-body);
  }

  .dokk-chat__alert :global(.dokk-icon) {
    color: var(--dokk-color-danger-400);
  }
</style>
