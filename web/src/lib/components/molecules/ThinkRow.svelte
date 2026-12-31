<script lang="ts">
  import Icon from '../atoms/Icon.svelte';
  import Markdown from './Markdown.svelte';
  import TextShimmer from './TextShimmer.svelte';

  let {
    reasoning = '',
    streaming = false,
    expanded = $bindable(false)
  }: {
    reasoning?: string;
    streaming?: boolean;
    expanded?: boolean;
  } = $props();

  const detailsId = $props.id();

  function firstLine(text: string): string {
    const newline = text.indexOf('\n');
    return newline === -1 ? text : text.slice(0, newline);
  }

  function latestCompletedParagraphFirstLine(text: string): string {
    let summary = '';
    let paragraphStart = 0;
    const separator = /\r?\n(?:[\t ]*\r?\n)+/g;
    while (true) {
      const nextParagraph = separator.exec(text);
      const paragraphEnd =
        nextParagraph === null
          ? text.length
          : nextParagraph.index + nextParagraph[0].indexOf('\n');
      const newline = text.indexOf('\n', paragraphStart);
      if (newline !== -1 && newline <= paragraphEnd) {
        const candidate = text.slice(paragraphStart, newline).trim();
        if (candidate !== '') summary = candidate;
      }
      if (nextParagraph === null) return summary;
      paragraphStart = nextParagraph.index + nextParagraph[0].length;
    }
  }

  const body = $derived(reasoning.trim());
  const summarySource = $derived(
    streaming ? latestCompletedParagraphFirstLine(body) : firstLine(body)
  );
  const summary = $derived(summarySource.replaceAll('**', '').trim());
  const preview = $derived(!expanded && summary !== '');

  function toggle() {
    expanded = !expanded;
  }
</script>

{#if body}
  <div
    class="dokk-think"
    data-expanded={expanded || undefined}
    data-preview={preview || undefined}
    data-streaming={streaming || undefined}
  >
    <button
      type="button"
      class="dokk-think__row"
      aria-expanded={expanded}
      aria-controls={detailsId}
      onclick={toggle}
    >
      <span class="dokk-think__leading">
        {#if expanded}
          <Icon name="chevronUp" size="compact" />
        {:else}
          <span class="dokk-think__icon-idle">
            <Icon name="sparkles" size="compact" />
          </span>
          <span class="dokk-think__chevron-hover">
            <Icon name="chevronDown" size="compact" />
          </span>
        {/if}
      </span>
      <TextShimmer active={streaming}>
        <span class="dokk-think__title">Think</span>
        {#if preview}
          <span class="dokk-think__separator" aria-hidden="true"></span>
          <span
            class="dokk-think__summary"
            data-streaming={streaming || undefined}
          >
            <span class="dokk-think__summary-text">{summary}</span>
          </span>
        {/if}
      </TextShimmer>
    </button>
    <div
      class="dokk-think__body"
      id={detailsId}
      hidden={!expanded}
      role="region"
      aria-label="Reasoning"
    >
      <Markdown text={body} compact />
    </div>
  </div>
{/if}

<style>
  .dokk-think {
    display: flex;
    flex-direction: column;
    width: 100%;
    min-width: 0;
  }

  .dokk-think:not([data-expanded]) {
    contain: size layout;
    height: var(--dokk-component-chatProcess-row-height);
  }

  .dokk-think__row {
    display: flex;
    align-items: center;
    width: 100%;
    min-width: 0;
    height: var(--dokk-component-chatProcess-row-height);
    padding: 0;
    border: none;
    background: transparent;
    color: var(--dokk-semantic-onSurfaceTertiary);
    font: var(--dokk-style-row);
    text-align: left;
    cursor: pointer;
    overflow: hidden;
    transition: color var(--dokk-motion-duration-short)
      var(--dokk-motion-easing-standard);
  }

  .dokk-think[data-expanded] .dokk-think__row {
    position: sticky;
    top: 0;
    z-index: var(--dokk-zIndex-base);
    background: var(--dokk-semantic-background);
  }

  @media (hover: hover) {
    .dokk-think__row:hover {
      color: var(--dokk-semantic-onSurfaceSecondary);
    }
  }

  .dokk-think__row:focus-visible {
    outline: var(--dokk-borderWidth-focusRing) solid
      var(--dokk-semantic-focusRing);
    outline-offset: calc(-1 * var(--dokk-borderWidth-focusRing));
  }

  .dokk-think__leading {
    position: relative;
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--dokk-component-chatProcess-leading);
    height: var(--dokk-component-chatProcess-leading);
    margin-right: var(--dokk-component-chatProcess-leading-gap);
    color: inherit;
  }

  .dokk-think__icon-idle,
  .dokk-think__chevron-hover {
    display: inline-flex;
    transition: opacity var(--dokk-motion-duration-short)
      var(--dokk-motion-easing-standard);
  }

  .dokk-think__chevron-hover {
    position: absolute;
    inset: 0;
    margin: auto;
    opacity: 0;
  }

  @media (hover: hover) {
    .dokk-think__row:hover .dokk-think__icon-idle {
      opacity: 0;
    }

    .dokk-think__row:hover .dokk-think__chevron-hover {
      opacity: 1;
    }
  }

  .dokk-think__title {
    flex: none;
    font: var(--dokk-style-row);
    font-weight: var(--dokk-font-weight-regular);
    color: inherit;
  }

  .dokk-think__separator {
    flex: none;
    width: var(--dokk-spacing-xxxs);
    height: var(--dokk-spacing-xxxs);
    margin: 0 var(--dokk-spacing-sm);
    border-radius: var(--dokk-radius-pill);
    corner-shape: var(--dokk-cornerShape-round);
    background: var(--dokk-semantic-onSurfaceMuted);
  }

  .dokk-think__summary {
    min-width: 0;
    overflow: hidden;
    flex: 1 1 auto;
    font: var(--dokk-style-subhead);
    line-height: var(--dokk-lineHeight-subhead);
    white-space: nowrap;
    color: inherit;
  }

  .dokk-think__summary-text {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .dokk-think__summary[data-streaming] {
    mask-image: linear-gradient(
      to right,
      black calc(100% - var(--dokk-component-chatProcess-stream-fade)),
      transparent
    );
  }

  .dokk-think__summary[data-streaming] .dokk-think__summary-text {
    overflow: visible;
    text-overflow: clip;
  }

  .dokk-think__body {
    min-width: 0;
    padding: var(--dokk-component-chatProcess-think-body-pad-y) 0
      var(--dokk-component-chatProcess-think-body-pad-y)
      var(--dokk-component-chatProcess-think-indent);
  }

  .dokk-think__body[hidden] {
    display: none;
  }

  @media (prefers-reduced-motion: reduce) {
    .dokk-think__row,
    .dokk-think__icon-idle,
    .dokk-think__chevron-hover {
      transition: none;
    }
  }
</style>
