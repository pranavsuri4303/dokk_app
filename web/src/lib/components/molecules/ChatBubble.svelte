<script lang="ts">
  let {
    role = 'assistant',
    children
  }: {
    role?: 'user' | 'assistant' | 'tool' | 'citation';
    children?: import('svelte').Snippet;
  } = $props();
</script>

<div class="dokk-chat-bubble" data-role={role}>
  <div class="dokk-chat-bubble__content">
    {@render children?.()}
  </div>
</div>

<style>
  .dokk-chat-bubble {
    display: flex;
    max-width: var(--dokk-component-chatBubble-max-width);
    padding: var(--dokk-component-chatBubble-padding-y) var(--dokk-component-chatBubble-padding-x);
    border-radius: var(--dokk-radius-lg);
    font: var(--dokk-style-body);
    line-height: var(--dokk-lineHeight-body);
  }

  .dokk-chat-bubble[data-role='user'] {
    align-self: flex-end;
    background: var(--dokk-semantic-userBubble);
    color: var(--dokk-semantic-onUserBubble);
  }

  .dokk-chat-bubble[data-role='assistant'] {
    align-self: flex-start;
    background: var(--dokk-semantic-assistantBubble);
    color: var(--dokk-semantic-onAssistantBubble);
  }

  .dokk-chat-bubble[data-role='tool'] {
    align-self: flex-start;
    background: var(--dokk-semantic-toolEventSurface);
    color: var(--dokk-semantic-onToolEventSurface);
    border-left: var(--dokk-borderWidth-thick) solid var(--dokk-color-teal-400);
  }

  .dokk-chat-bubble[data-role='citation'] {
    align-self: flex-start;
    background: var(--dokk-semantic-citationSurface);
    color: var(--dokk-semantic-onCitationSurface);
    border-left: var(--dokk-borderWidth-thick) solid var(--dokk-color-indigo-400);
  }

  .dokk-chat-bubble__content {
    width: 100%;
    overflow-wrap: break-word;
  }
</style>