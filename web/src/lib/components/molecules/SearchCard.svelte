<script lang="ts">
  import { headTailCap } from '$lib/terminal/headTailCap';

  export interface SearchCardMatch {
    lineNumber: number;
    line: string;
  }

  export interface SearchCardFile {
    path: string;
    matches: readonly SearchCardMatch[];
  }

  type SearchRow =
    | {
        type: 'file';
        path: string;
        count: number;
        index: number;
        collapsed: boolean;
      }
    | {
        type: 'match';
        lineNumber: number;
        line: string;
        key: string;
        fileIndex: number;
      }
    | { type: 'path'; path: string };

  let {
    kind,
    files = [],
    paths = [],
    truncated = false,
    total,
    maxLines = 8,
    copyLabel = 'Copy',
    copiedLabel = 'Copied',
    noResultsLabel = 'No results',
    collapseLabel = 'Collapse',
    expandLabel = (hidden: number) => `… ${hidden} more lines`,
    pathsSummary = (shown: number, found: number, capped: boolean) =>
      capped ? `${shown} / ${found} paths` : `${shown} paths`,
    matchesSummary = (
      shown: number,
      found: number,
      fileCount: number,
      capped: boolean,
    ) =>
      capped
        ? `${shown} / ${found} matches · ${fileCount} files`
        : `${shown} matches · ${fileCount} files`,
  }: {
    kind: 'matches' | 'paths';
    files?: readonly SearchCardFile[];
    paths?: readonly string[];
    truncated?: boolean;
    total?: number;
    maxLines?: number;
    copyLabel?: string;
    copiedLabel?: string;
    noResultsLabel?: string;
    collapseLabel?: string;
    expandLabel?: (hidden: number) => string;
    pathsSummary?: (shown: number, found: number, capped: boolean) => string;
    matchesSummary?: (
      shown: number,
      found: number,
      fileCount: number,
      capped: boolean,
    ) => string;
  } = $props();

  let expanded = $state(false);
  let copied = $state(false);
  let collapsed = $state<number[]>([]);

  const shown = $derived(
    kind === 'paths'
      ? paths.length
      : files.reduce((sum, file) => sum + file.matches.length, 0),
  );
  const found = $derived(total ?? shown);
  const summary = $derived(
    kind === 'paths'
      ? pathsSummary(shown, found, truncated)
      : matchesSummary(shown, found, files.length, truncated),
  );
  const rows = $derived.by((): SearchRow[] => {
    if (kind === 'paths') {
      return paths.map((path): SearchRow => ({ type: 'path', path }));
    }
    const next: SearchRow[] = [];
    files.forEach((file, index) => {
      const isCollapsed = collapsed.includes(index);
      next.push({
        type: 'file',
        path: file.path,
        count: file.matches.length,
        index,
        collapsed: isCollapsed,
      });
      if (isCollapsed) return;
      for (const match of file.matches) {
        next.push({
          type: 'match',
          lineNumber: match.lineNumber,
          line: match.line,
          key: `${index}:${match.lineNumber}`,
          fileIndex: index,
        });
      }
    });
    return next;
  });
  const empty = $derived(rows.length === 0);
  const cap = $derived(headTailCap(rows.length, maxLines, expanded));
  const head = $derived(cap.capped ? rows.slice(0, cap.headLines) : rows);
  const naturalTail = $derived(
    cap.capped ? rows.slice(rows.length - cap.tailLines) : [],
  );
  const tailLead = $derived(naturalTail[0]);
  const tailHeader = $derived.by(() => {
    if (tailLead?.type !== 'match') return undefined;
    if (
      head.some(
        (row) => row.type === 'file' && row.index === tailLead.fileIndex,
      )
    )
      return undefined;
    return rows.find(
      (row): row is Extract<SearchRow, { type: 'file' }> =>
        row.type === 'file' && row.index === tailLead.fileIndex,
    );
  });
  const tail = $derived(
    tailHeader === undefined ? naturalTail : naturalTail.slice(1),
  );

  function rowKey(row: SearchRow): string {
    if (row.type === 'match') return `match:${row.key}`;
    if (row.type === 'file') return `file:${row.index}`;
    return `path:${row.path}`;
  }

  function copyPayload(): string {
    if (kind === 'paths') return paths.join('\n');
    return files
      .map((file) =>
        [
          file.path,
          ...file.matches.map((m) => `${m.lineNumber}: ${m.line}`),
        ].join('\n'),
      )
      .join('\n\n');
  }

  async function onCopy() {
    if (copied || empty) return;
    try {
      await navigator.clipboard.writeText(copyPayload());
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

  function toggleFile(index: number) {
    collapsed = collapsed.includes(index)
      ? collapsed.filter((value) => value !== index)
      : [...collapsed, index];
  }
</script>

{#snippet renderRow(row: SearchRow)}
  {#if row.type === 'path'}
    <div class="dokk-search-card__line">{row.path}</div>
  {:else if row.type === 'match'}
    <div class="dokk-search-card__line">
      <span class="dokk-search-card__line-number">{row.lineNumber}: </span>
      {row.line}
    </div>
  {:else}
    <button
      type="button"
      class="dokk-search-card__file"
      aria-expanded={!row.collapsed}
      onclick={() => toggleFile(row.index)}
    >
      <span class="dokk-search-card__file-path">{row.path}</span>
      <span class="dokk-search-card__file-count">{row.count}</span>
    </button>
  {/if}
{/snippet}

<div class="dokk-search-card" data-search={kind}>
  <div class="dokk-search-card__header">
    <span class="dokk-search-card__summary">{summary}</span>
    {#if !empty}
      <button type="button" class="dokk-search-card__copy" onclick={onCopy}>
        {copied ? copiedLabel : copyLabel}
      </button>
    {/if}
  </div>
  {#if empty}
    <div class="dokk-search-card__empty">{noResultsLabel}</div>
  {:else}
    <div class="dokk-search-card__body">
      {#each head as row (rowKey(row))}
        {@render renderRow(row)}
      {/each}
      {#if cap.hidden > 0}
        <button
          type="button"
          class="dokk-search-card__expand"
          aria-expanded={expanded}
          aria-label={expanded ? collapseLabel : expandLabel(cap.hidden)}
          onclick={toggleExpanded}
        >
          {expanded ? collapseLabel : expandLabel(cap.hidden)}
        </button>
      {/if}
      {#if tailHeader}
        {@render renderRow(tailHeader)}
      {/if}
      {#each tail as row (rowKey(row))}
        {@render renderRow(row)}
      {/each}
    </div>
  {/if}
</div>

<style>
  .dokk-search-card {
    margin: var(--dokk-component-toolCallCard-detail-margin) 0
      var(--dokk-component-toolCallCard-detail-margin)
      var(--dokk-component-toolCallCard-detail-margin);
    color: var(--dokk-semantic-onCodeSurface);
    background: var(--dokk-semantic-codeSurface);
    border-radius: var(--dokk-radius-xl);
  }

  .dokk-search-card__header {
    display: flex;
    align-items: center;
    gap: var(--dokk-component-terminalBlock-banner-gap);
    padding: var(--dokk-component-terminalBlock-banner-pad-y)
      var(--dokk-component-terminalBlock-banner-pad-x);
    user-select: none;
  }

  .dokk-search-card__summary {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font: var(--dokk-style-subhead);
    color: var(--dokk-semantic-onSurfaceSecondary);
  }

  .dokk-search-card__copy {
    flex: none;
    background: transparent;
    border: none;
    padding: 0;
    margin: 0;
    color: var(--dokk-semantic-onSurfaceSecondary);
    cursor: pointer;
    font: var(--dokk-style-subhead);
  }

  .dokk-search-card__body {
    padding: var(--dokk-spacing-sm) var(--dokk-spacing-mdPlus)
      var(--dokk-spacing-md) 0;
    font: var(--dokk-style-codeBlock);
    overflow-x: auto;
    overflow-y: hidden;
  }

  .dokk-search-card__line {
    min-height: var(--dokk-component-terminalBlock-line-height);
    padding-left: var(--dokk-spacing-mdPlus);
    white-space: pre;
  }

  .dokk-search-card__line-number {
    color: var(--dokk-semantic-onSurfaceTertiary);
  }

  .dokk-search-card__file {
    display: flex;
    align-items: baseline;
    gap: var(--dokk-spacing-sm);
    width: 100%;
    min-height: var(--dokk-component-terminalBlock-line-height);
    padding: 0 var(--dokk-spacing-mdPlus);
    border: none;
    background: transparent;
    cursor: pointer;
    font: inherit;
    text-align: left;
  }

  .dokk-search-card__file-path {
    min-width: 0;
    font-weight: var(--dokk-font-weight-medium);
    color: var(--dokk-semantic-onCodeSurface);
    white-space: pre;
  }

  .dokk-search-card__file-count {
    flex: none;
    color: var(--dokk-semantic-onSurfaceTertiary);
  }

  .dokk-search-card__expand {
    display: block;
    width: 100%;
    padding: 0 var(--dokk-spacing-mdPlus);
    border: none;
    background: transparent;
    color: var(--dokk-semantic-onSurfaceTertiary);
    cursor: pointer;
    font: inherit;
    text-align: left;
    user-select: none;
  }

  .dokk-search-card__copy:focus-visible,
  .dokk-search-card__file:focus-visible,
  .dokk-search-card__expand:focus-visible {
    outline: var(--dokk-borderWidth-focusRing) solid
      var(--dokk-semantic-focusRing);
    outline-offset: calc(-1 * var(--dokk-borderWidth-focusRing));
  }

  @media (hover: hover) {
    .dokk-search-card__expand:hover {
      color: var(--dokk-semantic-onSurfaceSecondary);
    }
  }

  .dokk-search-card__empty {
    padding: var(--dokk-spacing-md) var(--dokk-spacing-mdPlus);
    font: var(--dokk-style-codeBlock);
    color: var(--dokk-semantic-onSurfaceTertiary);
  }
</style>
