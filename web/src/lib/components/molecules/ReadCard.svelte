<script lang="ts">
  import { headTailCap } from '$lib/terminal/headTailCap';

  export interface ReadCardLine {
    number: number;
    text: string;
  }

  let {
    title,
    lines,
    totalLines,
    lang,
    maxLines = 8,
    copyLabel = 'Copy',
    copiedLabel = 'Copied',
    collapseLabel = 'Collapse',
    expandLabel = (hidden: number) => `… ${hidden} more lines`,
    windowLabel = (shown: number, total: number) =>
      `showing ${shown} of ${total}`,
  }: {
    title?: string;
    lines: readonly ReadCardLine[];
    totalLines?: number;
    lang?: string;
    maxLines?: number;
    copyLabel?: string;
    copiedLabel?: string;
    collapseLabel?: string;
    expandLabel?: (hidden: number) => string;
    windowLabel?: (shown: number, total: number) => string;
  } = $props();

  let expanded = $state(false);
  let copied = $state(false);
  let wrapped = $state(false);

  const raw = $derived(lines.map((line) => line.text).join('\n'));
  const total = $derived(totalLines ?? lines.length);
  const windowed = $derived(lines.length < total);
  const cap = $derived(headTailCap(lines.length, maxLines, expanded));
  const visibleHead = $derived(
    cap.capped ? lines.slice(0, cap.headLines) : lines,
  );
  const visibleTail = $derived(
    cap.capped ? lines.slice(lines.length - cap.tailLines) : [],
  );
  const gutterDigits = $derived(
    lines.reduce(
      (digits, line) => Math.max(digits, String(line.number).length),
      3,
    ),
  );

  async function onCopy() {
    if (copied || lines.length === 0) return;
    try {
      await navigator.clipboard.writeText(raw);
      copied = true;
      setTimeout(() => {
        copied = false;
      }, 1000);
    } catch {
      copied = false;
    }
  }

  function toggleExpanded() {
    expanded = !expanded;
  }

  function toggleWrap() {
    wrapped = !wrapped;
  }
</script>

<div
  class="dokk-read-card"
  data-read=""
  data-code-wrap={wrapped}
  style:--dokk-read-gutter="{gutterDigits}ch"
>
  <div class="dokk-read-card__header">
    <div class="dokk-read-card__heading">
      {#if lang}
        <span class="dokk-read-card__lang">{lang}</span>
      {/if}
      {#if title}
        <span class="dokk-read-card__title" {title}>{title}</span>
      {/if}
    </div>
    <div class="dokk-read-card__actions">
      {#if windowed}
        <span class="dokk-read-card__status"
          >{windowLabel(lines.length, total)}</span
        >
      {/if}
      <button
        type="button"
        class="dokk-read-card__action"
        aria-pressed={wrapped}
        aria-label={wrapped ? 'Unwrap lines' : 'Wrap lines'}
        onclick={toggleWrap}
      >
        {wrapped ? 'Unwrap' : 'Wrap'}
      </button>
      {#if lines.length > 0}
        <button type="button" class="dokk-read-card__action" onclick={onCopy}>
          {copied ? copiedLabel : copyLabel}
        </button>
      {/if}
    </div>
  </div>
  <div class="dokk-read-card__body">
    {#each visibleHead as line (line.number)}
      <div class="dokk-read-card__line">
        <span class="dokk-read-card__gutter" aria-hidden="true"
          >{line.number}</span
        >
        <span class="dokk-read-card__content">{line.text}</span>
      </div>
    {/each}
    {#if cap.hidden > 0}
      <button
        type="button"
        class="dokk-read-card__expand"
        aria-expanded={expanded}
        aria-label={expanded ? collapseLabel : expandLabel(cap.hidden)}
        onclick={toggleExpanded}
      >
        {expanded ? collapseLabel : expandLabel(cap.hidden)}
      </button>
    {/if}
    {#each visibleTail as line (line.number)}
      <div class="dokk-read-card__line">
        <span class="dokk-read-card__gutter" aria-hidden="true"
          >{line.number}</span
        >
        <span class="dokk-read-card__content">{line.text}</span>
      </div>
    {/each}
  </div>
</div>

<style>
  .dokk-read-card {
    margin: var(--dokk-component-toolCallCard-detail-margin) 0
      var(--dokk-component-toolCallCard-detail-margin)
      var(--dokk-component-toolCallCard-detail-margin);
    color: var(--dokk-semantic-onCodeSurface);
    background: var(--dokk-semantic-codeSurface);
    border-radius: var(--dokk-radius-xl);
    font: var(--dokk-style-codeBlock);
    overflow: hidden;
  }

  .dokk-read-card__header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dokk-spacing-md);
    padding: var(--dokk-spacing-snug) var(--dokk-spacing-lg)
      var(--dokk-spacing-sm) var(--dokk-spacing-xlTight);
    color: var(--dokk-semantic-onSurfaceSecondary);
    font: var(--dokk-style-codeBlockSmall);
    user-select: none;
  }

  .dokk-read-card__heading {
    display: flex;
    align-items: baseline;
    gap: var(--dokk-spacing-md);
    min-width: 0;
  }

  .dokk-read-card__lang,
  .dokk-read-card__title,
  .dokk-read-card__status {
    color: var(--dokk-semantic-onSurfaceTertiary);
  }

  .dokk-read-card__lang {
    flex: none;
    font-family: var(--dokk-font-family-mono);
  }

  .dokk-read-card__title {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .dokk-read-card__actions {
    display: flex;
    align-items: center;
    gap: var(--dokk-spacing-xs);
    flex: none;
  }

  .dokk-read-card__status {
    margin-right: var(--dokk-spacing-sm);
    white-space: nowrap;
  }

  .dokk-read-card__action {
    padding: 0;
    border: none;
    background: transparent;
    color: var(--dokk-semantic-onSurfaceSecondary);
    cursor: pointer;
    font: inherit;
  }

  .dokk-read-card__action:focus-visible,
  .dokk-read-card__expand:focus-visible {
    outline: var(--dokk-borderWidth-focusRing) solid
      var(--dokk-semantic-focusRing);
    outline-offset: calc(-1 * var(--dokk-borderWidth-focusRing));
  }

  .dokk-read-card__body {
    padding: var(--dokk-spacing-tight) var(--dokk-spacing-xlTight)
      var(--dokk-spacing-lgPlus);
    overflow-x: auto;
  }

  .dokk-read-card__line {
    display: flex;
    min-height: 1lh;
    white-space: pre;
  }

  .dokk-read-card[data-code-wrap='true'] .dokk-read-card__line {
    white-space: pre-wrap;
  }

  .dokk-read-card__gutter {
    flex: none;
    width: var(--dokk-read-gutter);
    margin-right: var(--dokk-spacing-md);
    text-align: right;
    color: var(--dokk-semantic-onSurfaceTertiary);
    user-select: none;
  }

  .dokk-read-card__content {
    min-width: 0;
    color: var(--dokk-semantic-onCodeSurface);
  }

  .dokk-read-card[data-code-wrap='true'] .dokk-read-card__content {
    overflow-wrap: anywhere;
  }

  .dokk-read-card__expand {
    display: block;
    width: 100%;
    padding: 0 0 0 calc(var(--dokk-read-gutter) + var(--dokk-spacing-md));
    border: none;
    background: transparent;
    color: var(--dokk-semantic-onSurfaceTertiary);
    cursor: pointer;
    font: inherit;
    text-align: left;
    user-select: none;
  }

  @media (hover: hover) {
    .dokk-read-card__expand:hover,
    .dokk-read-card__action:hover {
      color: var(--dokk-semantic-onSurfaceSecondary);
    }
  }
</style>
