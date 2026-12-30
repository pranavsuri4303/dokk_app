<script lang="ts">
  import { renderMarkdown } from '$lib/files/render';

  let { text = '' }: { text?: string } = $props();

  let html = $state('');
  let generation = 0;

  $effect(() => {
    const current = ++generation;
    if (!text.trim()) {
      html = '';
      return;
    }
    renderMarkdown(text).then((rendered) => {
      if (current === generation) html = rendered;
    });
  });
</script>

{#if html}
  <!-- sanitized by DOMPurify inside renderMarkdown -->
  <div class="dokk-markdown">{@html html}</div>
{:else}
  <div class="dokk-markdown dokk-markdown--plain">{text}</div>
{/if}

<style>
  .dokk-markdown {
    color: var(--dokk-semantic-onAssistantBubble);
    font: var(--dokk-style-body);
    line-height: var(--dokk-lineHeight-body);
    overflow-wrap: break-word;
    white-space: normal;
  }

  .dokk-markdown--plain {
    white-space: pre-wrap;
  }

  .dokk-markdown :global(p) {
    margin: 0 0 var(--dokk-spacing-sm);
  }

  .dokk-markdown :global(p:last-child) {
    margin-bottom: 0;
  }

  .dokk-markdown :global(h1),
  .dokk-markdown :global(h2),
  .dokk-markdown :global(h3),
  .dokk-markdown :global(h4) {
    margin: var(--dokk-spacing-md) 0 var(--dokk-spacing-xs);
    color: var(--dokk-semantic-onSurface);
    font-weight: var(--dokk-font-weight-semibold);
    line-height: var(--dokk-lineHeight-heading);
  }

  .dokk-markdown :global(ul),
  .dokk-markdown :global(ol) {
    margin: 0 0 var(--dokk-spacing-sm);
    padding-left: var(--dokk-spacing-lg);
  }

  .dokk-markdown :global(li) {
    margin: var(--dokk-spacing-xs) 0;
  }

  .dokk-markdown :global(pre) {
    margin: var(--dokk-spacing-sm) 0;
    padding: var(--dokk-spacing-sm) var(--dokk-spacing-md);
    border-radius: var(--dokk-radius-md);
    background: var(--dokk-semantic-codeSurface);
    color: var(--dokk-semantic-onCodeSurface);
    overflow-x: auto;
    white-space: pre;
  }

  .dokk-markdown :global(code) {
    font: var(--dokk-style-code);
  }

  .dokk-markdown :global(p code),
  .dokk-markdown :global(li code) {
    padding: 1px var(--dokk-spacing-xs);
    border-radius: var(--dokk-radius-sm);
    background: var(--dokk-semantic-codeSurface);
    color: var(--dokk-semantic-onCodeSurface);
  }

  .dokk-markdown :global(a) {
    color: var(--dokk-semantic-accent);
  }

  .dokk-markdown :global(blockquote) {
    margin: var(--dokk-spacing-sm) 0;
    padding-left: var(--dokk-spacing-md);
    border-left: var(--dokk-borderWidth-thick) solid var(--dokk-semantic-outline);
    color: var(--dokk-semantic-onSurfaceSecondary);
  }
</style>
