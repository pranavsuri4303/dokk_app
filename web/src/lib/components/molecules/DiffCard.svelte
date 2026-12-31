<script lang="ts">
  import { headTailCap } from '$lib/terminal/headTailCap';

  export type DiffCardKind = 'path' | 'del' | 'add' | 'context' | 'gap';

  export interface DiffCardLine {
    kind: DiffCardKind;
    text: string;
  }

  let {
    title,
    lang,
    lines,
    maxLines = 9,
    copyLabel = 'Copy',
    copiedLabel = 'Copied',
    collapseLabel = 'Collapse',
    expandLabel = (hidden: number) => `… ${hidden} more lines`,
  }: {
    title?: string;
    lang?: string;
    lines: readonly DiffCardLine[];
    maxLines?: number;
    copyLabel?: string;
    copiedLabel?: string;
    collapseLabel?: string;
    expandLabel?: (hidden: number) => string;
  } = $props();

  let expanded = $state(false);
  let copied = $state(false);
  let wrapped = $state(false);

  const cap = $derived(headTailCap(lines.length, maxLines, expanded));
  const visibleHead = $derived(
    cap.capped ? lines.slice(0, cap.headLines) : lines,
  );
  const visibleTail = $derived(
    cap.capped ? lines.slice(lines.length - cap.tailLines) : [],
  );

  function copyText(rows: readonly DiffCardLine[]): string {
    return rows
      .map((row) => {
        if (row.kind === 'del') return `- ${row.text}`;
        if (row.kind === 'add') return `+ ${row.text}`;
        if (row.kind === 'context') return `  ${row.text}`;
        return row.text;
      })
      .join('\n');
  }

  async function onCopy() {
    if (copied || lines.length === 0) return;
    try {
      await navigator.clipboard.writeText(copyText(lines));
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

  function lineKey(line: DiffCardLine, index: number): string {
    return `${index}:${line.kind}:${line.text}`;
  }
</script>

{#if lines.length > 0}
  <div class="dokk-diff-card" data-diff="" data-code-wrap={wrapped}>
    <div class="dokk-diff-card__header">
      <div class="dokk-diff-card__heading">
        {#if lang}
          <span class="dokk-diff-card__lang">{lang}</span>
        {/if}
        {#if title}
          <span class="dokk-diff-card__title" {title}>{title}</span>
        {/if}
      </div>
      <div class="dokk-diff-card__actions">
        <button
          type="button"
          class="dokk-diff-card__action"
          aria-pressed={wrapped}
          aria-label={wrapped ? 'Unwrap lines' : 'Wrap lines'}
          onclick={toggleWrap}
        >
          {wrapped ? 'Unwrap' : 'Wrap'}
        </button>
        <button type="button" class="dokk-diff-card__action" onclick={onCopy}>
          {copied ? copiedLabel : copyLabel}
        </button>
      </div>
    </div>
    <div class="dokk-diff-card__body">
      {#each visibleHead as line, index (lineKey(line, index))}
        <div class="dokk-diff-card__line" data-kind={line.kind}>
          {line.text}
        </div>
      {/each}
      {#if cap.hidden > 0}
        <button
          type="button"
          class="dokk-diff-card__expand"
          aria-expanded={expanded}
          aria-label={expanded ? collapseLabel : expandLabel(cap.hidden)}
          onclick={toggleExpanded}
        >
          {expanded ? collapseLabel : expandLabel(cap.hidden)}
        </button>
      {/if}
      {#each visibleTail as line, index (lineKey(line, cap.headLines + cap.hidden + index))}
        <div class="dokk-diff-card__line" data-kind={line.kind}>
          {line.text}
        </div>
      {/each}
    </div>
  </div>
{/if}

<style>
  .dokk-diff-card {
    margin: var(--dokk-component-toolCallCard-detail-margin) 0
      var(--dokk-component-toolCallCard-detail-margin)
      var(--dokk-component-toolCallCard-detail-margin);
    color: var(--dokk-semantic-onCodeSurface);
    background: var(--dokk-semantic-codeSurface);
    border-radius: var(--dokk-radius-xl);
    font: var(--dokk-style-codeBlock);
    overflow: hidden;
  }

  .dokk-diff-card__header {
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

  .dokk-diff-card__heading {
    display: flex;
    align-items: baseline;
    gap: var(--dokk-spacing-md);
    min-width: 0;
  }

  .dokk-diff-card__lang,
  .dokk-diff-card__title {
    color: var(--dokk-semantic-onSurfaceTertiary);
  }

  .dokk-diff-card__lang {
    flex: none;
    font-family: var(--dokk-font-family-mono);
  }

  .dokk-diff-card__title {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .dokk-diff-card__actions {
    display: flex;
    align-items: center;
    gap: var(--dokk-spacing-xs);
    flex: none;
  }

  .dokk-diff-card__action {
    padding: 0;
    border: none;
    background: transparent;
    color: var(--dokk-semantic-onSurfaceSecondary);
    cursor: pointer;
    font: inherit;
  }

  .dokk-diff-card__action:focus-visible,
  .dokk-diff-card__expand:focus-visible {
    outline: var(--dokk-borderWidth-focusRing) solid
      var(--dokk-semantic-focusRing);
    outline-offset: calc(-1 * var(--dokk-borderWidth-focusRing));
  }

  .dokk-diff-card__body {
    display: grid;
    grid-template-columns: minmax(max-content, 1fr);
    padding: var(--dokk-spacing-tight) 0 var(--dokk-spacing-lgPlus);
    overflow-x: auto;
  }

  .dokk-diff-card[data-code-wrap='true'] .dokk-diff-card__body {
    grid-template-columns: minmax(0, 1fr);
  }

  .dokk-diff-card__line {
    box-sizing: border-box;
    min-height: 1lh;
    padding: 0 var(--dokk-spacing-xlTight);
    white-space: pre;
  }

  .dokk-diff-card[data-code-wrap='true'] .dokk-diff-card__line {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .dokk-diff-card__line[data-kind='path'] {
    color: var(--dokk-semantic-onSurfaceSecondary);
    font-weight: var(--dokk-font-weight-medium);
  }

  .dokk-diff-card__line[data-kind='gap'] {
    color: var(--dokk-semantic-onSurfaceTertiary);
  }

  .dokk-diff-card__line[data-kind='del']::before {
    content: '- ';
  }

  .dokk-diff-card__line[data-kind='del'] {
    color: var(--dokk-semantic-onCodeSurface);
    background: var(--dokk-comp-code-diff-del-bg);
    box-shadow: inset var(--dokk-spacing-hair) 0 0
      var(--dokk-semantic-statusDangerPrimary);
  }

  .dokk-diff-card__line[data-kind='add']::before {
    content: '+ ';
  }

  .dokk-diff-card__line[data-kind='add'] {
    color: var(--dokk-semantic-onCodeSurface);
    background: var(--dokk-comp-code-diff-add-bg);
    box-shadow: inset var(--dokk-spacing-hair) 0 0
      var(--dokk-semantic-statusSuccessPrimary);
  }

  .dokk-diff-card__line[data-kind='context'] {
    color: var(--dokk-semantic-onSurfaceSecondary);
  }

  .dokk-diff-card__line[data-kind='context']::before {
    content: '  ';
  }

  .dokk-diff-card__expand {
    display: block;
    width: 100%;
    padding: 0 var(--dokk-spacing-xlTight);
    border: none;
    background: transparent;
    color: var(--dokk-semantic-onSurfaceTertiary);
    cursor: pointer;
    font: inherit;
    text-align: left;
    user-select: none;
  }

  @media (hover: hover) {
    .dokk-diff-card__expand:hover,
    .dokk-diff-card__action:hover {
      color: var(--dokk-semantic-onSurface);
    }
  }
</style>
