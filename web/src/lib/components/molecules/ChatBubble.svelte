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
    font: var(--dokk-style-body);
    line-height: var(--dokk-lineHeight-body);
  }

  .dokk-chat-bubble[data-role='user'] {
    align-self: flex-end;
    max-width: var(--dokk-component-chatBubble-max-width);
    padding: var(--dokk-component-chatBubble-padding-y) var(--dokk-component-chatBubble-padding-x);
    border-radius: var(--dokk-radius-lg);
    background: var(--dokk-semantic-userBubble);
    color: var(--dokk-semantic-onUserBubble);
  }

  .dokk-chat-bubble[data-role='assistant'] {
    align-self: stretch;
    width: 100%;
    padding: var(--dokk-spacing-xs) 0;
    background: transparent;
    color: var(--dokk-semantic-onAssistantBubble);
  }

  .dokk-chat-bubble[data-role='tool'],
  .dokk-chat-bubble[data-role='citation'] {
    align-self: stretch;
    width: 100%;
    padding: var(--dokk-spacing-sm) var(--dokk-spacing-md);
    border-radius: var(--dokk-radius-md);
    background: var(--dokk-semantic-surfaceContainerLow);
    color: var(--dokk-semantic-onSurfaceSecondary);
    border-left: var(--dokk-borderWidth-thick) solid var(--dokk-semantic-outline);
  }

  .dokk-chat-bubble[data-role='tool'] {
    border-left-color: var(--dokk-color-teal-400);
    color: var(--dokk-semantic-onToolEventSurface);
    background: var(--dokk-semantic-toolEventSurface);
  }

  .dokk-chat-bubble[data-role='citation'] {
    border-left-color: var(--dokk-color-indigo-400);
    color: var(--dokk-semantic-onCitationSurface);
    background: var(--dokk-semantic-citationSurface);
  }

  .dokk-chat-bubble__content {
    width: 100%;
    overflow-wrap: break-word;
  }
</style>
