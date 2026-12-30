<script lang="ts">
  import Button from '../atoms/Button.svelte';
  import Icon from '../atoms/Icon.svelte';
  import IconButton from '../atoms/IconButton.svelte';
  import Spinner from '../atoms/Spinner.svelte';
  import ApprovalCard from '../molecules/ApprovalCard.svelte';
  import ChatBubble from '../molecules/ChatBubble.svelte';
  import Composer from '../molecules/Composer.svelte';
  import EmptyState from '../molecules/EmptyState.svelte';
  import Markdown from '../molecules/Markdown.svelte';
  import Select from '../molecules/Select.svelte';
  import FilePathText from '../files/FilePathText.svelte';
  import { parseFileTokens } from '$lib/files/kind';
  import type { AppMessage, ApprovalView, ModelSummary } from '$lib/api/types';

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
    approvals = [],
    decidingApprovalId = null,
    permissionMode = 'supervised',
    filesOpen = false,
    onmodelchange,
    onsend,
    onstop,
    onretry,
    onretrymodels,
    onopenproviders,
    onapprove,
    onreject,
    onpermissionmodechange,
    ontogglefiles,
    onopenfile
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
    approvals?: ApprovalView[];
    decidingApprovalId?: string | null;
    permissionMode?: string;
    filesOpen?: boolean;
    onmodelchange: (id: string) => void;
    onsend: (text: string) => void;
    onstop: () => void;
    onretry: () => void;
    onretrymodels?: () => void;
    onopenproviders?: () => void;
    onapprove?: (id: string) => void;
    onreject?: (id: string) => void;
    onpermissionmodechange?: (mode: string) => void;
    ontogglefiles?: () => void;
    onopenfile?: (path: string, line: number | null) => void;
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

  function hasFileReference(text: string): boolean {
    return parseFileTokens(text).some((segment) => segment.type === 'link');
  }

  const modelOptions = $derived(
    models.map((model) => ({
      value: model.id,
      label: model.name || model.id
    }))
  );

  const modeOptions = [
    { value: 'supervised', label: 'Supervised' },
    { value: 'auto-accept-edits', label: 'Auto-accept edits' },
    { value: 'auto', label: 'Auto' },
    { value: 'full-access', label: 'Full access' }
  ];
</script>

<section class="dokk-chat" aria-labelledby="dokk-chat-title">
  <header class="dokk-chat__header">
    <h1 id="dokk-chat-title" class="dokk-chat__title">{title || 'New chat'}</h1>
    <div class="dokk-chat__controls">
      <div class="dokk-chat__model">
        {#if modelsError && models.length === 0}
          <span class="dokk-chat__model-error" role="alert">Models unavailable</span>
          {#if onretrymodels}
            <Button variant="ghost" size="sm" onclick={onretrymodels}>Retry</Button>
          {/if}
        {:else if modelsLoading && models.length === 0}
          <Spinner size="sm" />
          <span class="sr-only">Loading models</span>
        {:else if models.length === 0}
          <span class="dokk-chat__model-hint" role="status">No models</span>
          {#if onopenproviders}
            <Button variant="ghost" size="sm" onclick={onopenproviders}>
              Providers
            </Button>
          {/if}
          {#if onretrymodels}
            <Button variant="ghost" size="sm" onclick={onretrymodels}>Refresh</Button>
          {/if}
        {:else}
          <Select
            value={selectedModelId}
            options={modelOptions}
            placeholder="Model"
            disabled={streaming}
            ariaLabel="Model"
            onchange={onmodelchange}
          />
          {#if modelsError}
            <span class="dokk-chat__model-error" role="alert">Models unavailable</span>
          {/if}
        {/if}
      </div>
      {#if onpermissionmodechange}
        <div class="dokk-chat__mode">
          <Select
            value={permissionMode}
            options={modeOptions}
            placeholder="Mode"
            disabled={streaming}
            ariaLabel="Permission mode"
            onchange={onpermissionmodechange}
          />
        </div>
      {/if}
      {#if ontogglefiles}
        <div class="dokk-chat__files">
          <IconButton
            icon="panelRight"
            label="Toggle files panel"
            size="sm"
            variant="ghost"
            pressed={filesOpen}
            onclick={ontogglefiles}
          />
        </div>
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
                {#if bubbleRole(message.role) === 'user'}
                  {message.content}
                {:else if message.role === 'assistant' && message.done}
                  {#if hasFileReference(message.content)}
                    <FilePathText text={message.content} {onopenfile} />
                  {:else}
                    <Markdown text={message.content} />
                  {/if}
                {:else if message.role === 'assistant'}
                  <span class="dokk-chat__streaming">{message.content}</span>
                {:else}
                  <FilePathText text={message.content} {onopenfile} />
                {/if}
              {:else if !message.done}
                <span class="dokk-chat__thinking" role="status">
                  <Spinner size="sm" />
                  <span>Thinking…</span>
                </span>
              {/if}
            </ChatBubble>
            {#if streaming && message === messages[messages.length - 1] && message.role !== 'user' && message.content && !message.done}
              <span class="dokk-chat__caret" aria-hidden="true"></span>
            {/if}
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

  {#if approvals.length > 0}
    <div class="dokk-chat__approvals" aria-label="Pending approvals">
      {#each approvals as approval (approval.id)}
        <ApprovalCard
          {approval}
          busy={decidingApprovalId === approval.id}
          onallow={() => onapprove?.(approval.id)}
          onreject={() => onreject?.(approval.id)}
        />
      {/each}
    </div>
  {/if}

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
    padding: var(--dokk-spacing-sm) var(--dokk-spacing-xl);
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

  .dokk-chat__controls {
    display: flex;
    align-items: center;
    gap: var(--dokk-spacing-sm);
    flex-shrink: 0;
  }

  .dokk-chat__model,
  .dokk-chat__mode {
    display: flex;
    align-items: center;
    gap: var(--dokk-spacing-sm);
    flex-shrink: 0;
  }

  .dokk-chat__model-error {
    font: var(--dokk-style-caption);
    color: var(--dokk-color-danger-400);
  }

  .dokk-chat__model-hint {
    font: var(--dokk-style-caption);
    color: var(--dokk-semantic-onSurfaceMuted);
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
    gap: var(--dokk-spacing-lg);
    list-style: none;
    margin: 0 auto;
    padding: 0;
    max-width: var(--dokk-layout-content-maxWidth);
    width: 100%;
  }

  .dokk-chat__message {
    display: flex;
    flex-direction: column;
    align-items: stretch;
  }

  .dokk-chat__caret {
    display: inline-block;
    width: 7px;
    height: 1em;
    margin-top: var(--dokk-spacing-xs);
    background: var(--dokk-semantic-onSurface);
    animation: dokk-caret 1s steps(1) infinite;
  }

  @keyframes dokk-caret {
    50% {
      opacity: 0;
    }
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

  .dokk-chat__streaming {
    white-space: pre-wrap;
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

  .dokk-chat__approvals {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-sm);
    margin: 0 auto;
    max-width: var(--dokk-layout-content-maxWidth);
    width: 100%;
    padding: 0 var(--dokk-spacing-xl) var(--dokk-spacing-md);
  }
</style>
