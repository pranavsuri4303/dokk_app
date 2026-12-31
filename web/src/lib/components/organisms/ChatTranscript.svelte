<script lang="ts">
  import Button from '../atoms/Button.svelte';
  import ChatBubble from '../molecules/ChatBubble.svelte';
  import ToolActivityRow from '../molecules/ToolActivityRow.svelte';
  import EmptyState from '../molecules/EmptyState.svelte';
  import Markdown from '../molecules/Markdown.svelte';
  import ThinkRow from '../molecules/ThinkRow.svelte';
  import TextShimmer from '../molecules/TextShimmer.svelte';
  import BackToBottom from '../molecules/BackToBottom.svelte';
  import FilePathText from '../files/FilePathText.svelte';
  import { parseFileTokens } from '$lib/files/kind';
  import type { AppMessage } from '$lib/api/types';

  type ChatViewStatus = 'ready' | 'loading' | 'error';
  type ChatThreadMessage = AppMessage & { reasoning?: string };

  let {
    messages,
    status,
    error,
    streaming,
    hero = false,
    onretry,
    onopenfile,
  }: {
    messages: ChatThreadMessage[];
    status: ChatViewStatus;
    error: string | null;
    streaming: boolean;
    hero?: boolean;
    onretry: () => void;
    onopenfile?: (path: string, line: number | null) => void;
  } = $props();

  let scrollContainer: HTMLDivElement | undefined;
  let followingTail = $state(true);

  const FOLLOW_TAIL_PX = 48;

  function followTranscript(node: HTMLDivElement) {
    scrollContainer = node;
    const onScroll = () => {
      followingTail =
        node.scrollHeight - node.scrollTop - node.clientHeight <=
        FOLLOW_TAIL_PX;
    };
    node.addEventListener('scroll', onScroll);
    $effect(() => {
      messages;
      streaming;
      const last = messages[messages.length - 1];
      last?.content;
      last?.reasoning;
      if (!followingTail || hero) return;
      node.scrollTo({ top: node.scrollHeight });
    });
    return () => {
      node.removeEventListener('scroll', onScroll);
      if (scrollContainer === node) scrollContainer = undefined;
    };
  }

  function returnToBottom() {
    followingTail = true;
    scrollContainer?.scrollTo({ top: scrollContainer.scrollHeight });
  }

  function bubbleRole(role: AppMessage['role']): 'user' | 'assistant' {
    return role === 'user' ? 'user' : 'assistant';
  }

  function isActivityRole(
    role: AppMessage['role'],
  ): role is 'tool' | 'citation' {
    return role === 'tool' || role === 'citation';
  }

  function activitySummary(message: ChatThreadMessage): string {
    if (message.content) return message.content;
    return message.role === 'citation' ? 'Source' : 'Tool';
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

  function flowKind(
    message: ChatThreadMessage,
  ): 'user' | 'assistant' | 'process' {
    if (message.role === 'user') return 'user';
    if (isActivityRole(message.role)) return 'process';
    return 'assistant';
  }

  function afterProcess(index: number): boolean {
    const previous = index > 0 ? messages[index - 1] : undefined;
    return previous !== undefined && isActivityRole(previous.role);
  }

  const showBackToBottom = $derived(
    !hero && !followingTail && status === 'ready' && messages.length > 0,
  );
</script>

<div class="dokk-chat-transcript" data-hero={hero || undefined}>
  <div class="dokk-chat-transcript__scroll" {@attach followTranscript}>
    {#if status === 'loading'}
      <p class="dokk-chat-transcript__hint" role="status">
        Loading conversation…
      </p>
    {:else if status === 'error'}
      <div class="dokk-chat-transcript__open-error" role="alert">
        <p class="dokk-chat-transcript__open-error-text">
          {error ?? 'Could not load this conversation.'}
        </p>
        <Button variant="secondary" size="sm" onclick={onretry}>Retry</Button>
      </div>
    {:else if messages.length === 0}
      <div class="dokk-chat-transcript__hero">
        <EmptyState
          icon="chat"
          title="Start a conversation"
          description="Send a message below. Tools, retrieval, and subagents run on the server."
        />
      </div>
    {:else}
      <ol class="dokk-chat-transcript__messages" aria-label="Messages">
        {#each messages as message, index (message.id)}
          <li
            class="dokk-chat-transcript__message"
            data-kind={flowKind(message)}
            data-after-process={afterProcess(index) || undefined}
          >
            <span class="sr-only">{speaker(message.role)}:</span>
            {#if isActivityRole(message.role)}
              <ToolActivityRow
                kind={message.role}
                summary={activitySummary(message)}
              >
                {#if message.content}
                  <FilePathText text={message.content} {onopenfile} />
                {:else}
                  {activitySummary(message)}
                {/if}
              </ToolActivityRow>
            {:else}
              {#if message.role === 'assistant' && message.reasoning}
                <ThinkRow
                  reasoning={message.reasoning}
                  streaming={streaming && !message.done}
                />
              {/if}
              {#if message.content}
                <ChatBubble role={bubbleRole(message.role)}>
                  {#if bubbleRole(message.role) === 'user'}
                    {message.content}
                  {:else if message.role === 'assistant' && message.done && hasFileReference(message.content)}
                    <FilePathText text={message.content} {onopenfile} />
                  {:else}
                    <Markdown text={message.content} />
                  {/if}
                </ChatBubble>
              {/if}
            {/if}
          </li>
        {/each}
      </ol>
      {#if streaming}
        <div class="dokk-chat-transcript__running" role="status">
          <TextShimmer active>
            <span>Thinking…</span>
          </TextShimmer>
        </div>
      {/if}
    {/if}
    {#if error && status === 'ready'}
      <p class="dokk-chat-transcript__stream-error" role="alert">{error}</p>
    {/if}
  </div>
  <div class="dokk-chat-transcript__to-bottom">
    <BackToBottom visible={showBackToBottom} onclick={returnToBottom} />
  </div>
</div>

<style>
  .dokk-chat-transcript {
    position: relative;
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 0;
  }

  .dokk-chat-transcript[data-hero] {
    flex: 0 0 auto;
  }

  .dokk-chat-transcript__scroll {
    flex: 1;
    min-height: 0;
    overflow-x: clip;
    overflow-y: auto;
    padding: var(--dokk-spacing-lg)
      calc(
        var(--dokk-layout-composer-sideClearance) + var(--dokk-spacing-lg)
      );
  }

  .dokk-chat-transcript[data-hero] .dokk-chat-transcript__scroll {
    overflow: visible;
    padding: 0;
  }

  .dokk-chat-transcript__hero {
    display: flex;
    justify-content: center;
    width: 100%;
  }

  .dokk-chat-transcript__messages {
    display: flex;
    flex-direction: column;
    list-style: none;
    margin: 0 auto;
    padding: 0;
    max-width: var(
      --dokk-chat-content-width,
      var(--dokk-layout-content-maxWidth)
    );
    width: 100%;
  }

  .dokk-chat-transcript__message {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: var(--dokk-spacing-xs);
    margin-top: var(--dokk-spacing-xs);
    min-width: 0;
  }

  .dokk-chat-transcript__message:first-child {
    margin-top: 0;
  }

  .dokk-chat-transcript__message[data-kind='assistant'],
  .dokk-chat-transcript__message[data-kind='user'] {
    margin-top: var(--dokk-spacing-md);
  }

  .dokk-chat-transcript__message[data-kind='user'][data-after-process] {
    margin-top: var(--dokk-spacing-md);
  }

  .dokk-chat-transcript__message:first-child[data-kind='assistant'],
  .dokk-chat-transcript__message:first-child[data-kind='user'] {
    margin-top: 0;
  }

  .dokk-chat-transcript__hint,
  .dokk-chat-transcript__open-error,
  .dokk-chat-transcript__stream-error,
  .dokk-chat-transcript__running {
    max-width: var(
      --dokk-chat-content-width,
      var(--dokk-layout-content-maxWidth)
    );
    margin-left: auto;
    margin-right: auto;
    width: 100%;
  }

  .dokk-chat-transcript__hint {
    margin-top: 0;
    margin-bottom: 0;
    color: var(--dokk-semantic-onSurfaceTertiary);
    font: var(--dokk-style-subhead);
    line-height: var(--dokk-lineHeight-subheadTight);
  }

  .dokk-chat-transcript__open-error {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--dokk-spacing-sm);
  }

  .dokk-chat-transcript__open-error-text,
  .dokk-chat-transcript__stream-error {
    margin: 0;
    color: var(--dokk-semantic-statusDangerPrimary);
    font: var(--dokk-style-subhead);
    line-height: var(--dokk-lineHeight-subheadTight);
  }

  .dokk-chat-transcript__stream-error {
    margin-top: var(--dokk-spacing-md);
  }

  .dokk-chat-transcript__running {
    margin-top: var(--dokk-spacing-md);
    color: var(--dokk-semantic-accent);
    font-size: var(--dokk-font-size-small);
    line-height: var(--dokk-lineHeight-bodyRelaxed);
    user-select: none;
  }

  .dokk-chat-transcript__to-bottom {
    position: absolute;
    right: 0;
    bottom: var(--dokk-spacing-lg);
    left: 0;
    z-index: var(--dokk-zIndex-sticky);
    display: flex;
    justify-content: flex-end;
    height: 0;
    padding-right: max(
      calc(
        var(--dokk-layout-composer-sideClearance) + var(--dokk-spacing-lg)
      ),
      calc(
        (
            100% -
              var(
                --dokk-chat-content-width,
                var(--dokk-layout-content-maxWidth)
              )
          ) /
          2
      )
    );
    pointer-events: none;
  }

  .dokk-chat-transcript__to-bottom :global(.dokk-back-to-bottom) {
    margin-top: calc(
      -1 * (var(--dokk-spacing-xxl) + var(--dokk-spacing-xxxs))
    );
  }
</style>
