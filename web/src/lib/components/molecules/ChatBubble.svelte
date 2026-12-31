<script lang="ts">
  let {
    role = 'assistant',
    children
  }: {
    role?: 'user' | 'assistant';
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
  }

  .dokk-chat-bubble[data-role='user'] {
    align-self: flex-end;
    max-width: min(
      calc(100% * var(--dokk-component-chatBubble-max-width-ratio)),
      calc(100% * var(--dokk-component-chatBubble-max-width-cap))
    );
    padding: var(--dokk-component-chatBubble-padding-y)
      var(--dokk-component-chatBubble-padding-x);
    border-radius: var(--dokk-radius-xxl);
    background: var(--dokk-semantic-userBubble);
    color: var(--dokk-semantic-onUserBubble);
    font: var(--dokk-style-body);
    line-height: var(--dokk-lineHeight-bodyRelaxed);
    white-space: pre-wrap;
  }

  .dokk-chat-bubble[data-role='assistant'] {
    align-self: stretch;
    width: 100%;
    padding: 0;
    background: transparent;
    color: var(--dokk-semantic-onAssistantBubble);
    font: var(--dokk-style-markdownBase);
    line-height: var(--dokk-lineHeight-bodyWide);
  }

  .dokk-chat-bubble__content {
    width: 100%;
    overflow-wrap: break-word;
  }
</style>
