<script lang="ts">
  import { renderMarkdown } from '$lib/files/render';

  let { text = '', compact = false }: { text?: string; compact?: boolean } =
    $props();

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
  <div class="dokk-markdown" data-compact={compact}>{@html html}</div>
{:else}
  <div class="dokk-markdown dokk-markdown--plain" data-compact={compact}>
    {text}
  </div>
{/if}

<style>
  .dokk-markdown {
    color: var(--dokk-semantic-onAssistantBubble);
    font: var(--dokk-style-markdownBase);
    line-height: var(--dokk-lineHeight-bodyWide);
    overflow-wrap: break-word;
    white-space: normal;
  }

  .dokk-markdown--plain {
    white-space: pre-wrap;
  }

  .dokk-markdown :global(p) {
    margin: 0 0 var(--dokk-spacing-lg);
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
    margin: 0 0 var(--dokk-spacing-lg);
    padding-left: var(--dokk-spacing-lg);
  }

  .dokk-markdown :global(li) {
    margin: var(--dokk-spacing-xs) 0;
  }

  .dokk-markdown :global(pre) {
    margin: var(--dokk-spacing-lg) 0;
    padding: var(--dokk-spacing-sm) var(--dokk-spacing-md);
    border-radius: var(--dokk-radius-xl);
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
    padding: var(--dokk-spacing-xxxs) var(--dokk-spacing-xs);
    border-radius: var(--dokk-radius-sm);
    background: var(--dokk-semantic-codeSurface);
    color: var(--dokk-semantic-onCodeSurface);
  }

  .dokk-markdown :global(a) {
    color: var(--dokk-semantic-accent);
  }

  .dokk-markdown :global(blockquote) {
    margin: var(--dokk-spacing-lg) 0;
    padding-left: var(--dokk-spacing-md);
    border-left: var(--dokk-hairline-width) solid var(--dokk-semantic-outline);
    color: var(--dokk-semantic-onSurfaceSecondary);
  }

  .dokk-markdown[data-compact='true'] {
    color: var(--dokk-semantic-onSurfaceTertiary);
    font: var(--dokk-style-subhead);
    line-height: var(--dokk-lineHeight-subhead);
  }

  .dokk-markdown[data-compact='true'] :global(p),
  .dokk-markdown[data-compact='true'] :global(ul),
  .dokk-markdown[data-compact='true'] :global(ol),
  .dokk-markdown[data-compact='true'] :global(blockquote) {
    margin: var(--dokk-spacing-xs) 0;
  }

  .dokk-markdown[data-compact='true'] :global(h1),
  .dokk-markdown[data-compact='true'] :global(h2),
  .dokk-markdown[data-compact='true'] :global(h3),
  .dokk-markdown[data-compact='true'] :global(h4) {
    margin: var(--dokk-spacing-sm) 0 var(--dokk-spacing-xs);
    font: inherit;
    font-weight: var(--dokk-font-weight-semibold);
    color: inherit;
  }

  .dokk-markdown[data-compact='true'] :global(li:not(:first-child)) {
    margin-top: var(--dokk-spacing-xxxs);
  }

  .dokk-markdown[data-compact='true'] :global(blockquote) {
    padding-left: var(--dokk-spacing-sm);
  }

  .dokk-markdown[data-compact='true'] :global(a) {
    color: inherit;
    font-weight: inherit;
  }

  .dokk-markdown[data-compact='true'] :global(pre) {
    margin: var(--dokk-spacing-sm) 0;
  }
</style>
