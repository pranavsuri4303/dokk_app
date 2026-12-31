<script lang="ts">
  import IconButton from '../atoms/IconButton.svelte';
  import Input from '../atoms/Input.svelte';
  import Spinner from '../atoms/Spinner.svelte';

  let {
    lines = [],
    startLine = 1,
    diff = false,
    highlightLine = null,
    eof = true,
    loadingMore = false,
    onloadmore
  }: {
    lines: string[];
    startLine?: number;
    diff?: boolean;
    highlightLine?: number | null;
    eof?: boolean;
    loadingMore?: boolean;
    onloadmore?: () => void;
  } = $props();

  let wrap = $state(false);
  let findQuery = $state('');
  let activeMatch = $state(0);
  let copied = $state(false);
  let codeEl: HTMLElement | undefined = $state();

  const findQueryLower = $derived(findQuery.toLowerCase());

  const matches = $derived.by(() => {
    if (!findQueryLower) return [] as number[];
    const found: number[] = [];
    for (let i = 0; i < lines.length; i += 1) {
      const lower = lines[i].toLowerCase();
      let pos = 0;
      while (true) {
        const at = lower.indexOf(findQueryLower, pos);
        if (at < 0) break;
        found.push(i);
        pos = at + findQueryLower.length;
      }
    }
    return found;
  });

  const activeMatchLine = $derived(matches[activeMatch]);

  $effect(() => {
    const index = activeMatchLine ?? matches[0];
    if (index === undefined) return;
    const el = codeEl?.querySelector(`[data-line="${startLine + index}"]`);
    el?.scrollIntoView({ block: 'center' });
  });

  function lineParts(line: string): { text: string; match: boolean }[] {
    if (!findQueryLower) return [{ text: line, match: false }];
    const lower = line.toLowerCase();
    const parts: { text: string; match: boolean }[] = [];
    let pos = 0;
    while (true) {
      const at = lower.indexOf(findQueryLower, pos);
      if (at < 0) break;
      if (at > pos) parts.push({ text: line.slice(pos, at), match: false });
      parts.push({
        text: line.slice(at, at + findQueryLower.length),
        match: true
      });
      pos = at + findQueryLower.length;
    }
    if (pos < line.length) parts.push({ text: line.slice(pos), match: false });
    return parts;
  }

  function diffClass(line: string): string {
    if (!diff) return '';
    if (
      line.startsWith('diff ') ||
      line.startsWith('index ') ||
      line.startsWith('@@') ||
      line.startsWith('+++') ||
      line.startsWith('---')
    ) {
      return 'meta';
    }
    if (line.startsWith('+')) return 'add';
    if (line.startsWith('-')) return 'del';
    return '';
  }

  async function copyAll(): Promise<void> {
    try {
      await navigator.clipboard.writeText(lines.join('\n'));
      copied = true;
      setTimeout(() => (copied = false), 1500);
    } catch {
      // clipboard unavailable
    }
  }

  function findNext(delta: number): void {
    if (matches.length === 0) return;
    activeMatch =
      (activeMatch + delta + matches.length) % matches.length;
  }

  function onFindInput(): void {
    activeMatch = 0;
  }
</script>

<div class="dokk-code" data-wrap={wrap}>
  <div class="dokk-code__toolbar" role="toolbar" aria-label="Code viewer tools">
    <div class="dokk-code__find">
      <Input
        type="text"
        bind:value={findQuery}
        placeholder="Find in file"
        ariaLabel="Find in file"
        size="xs"
        oninput={onFindInput}
      />
      <span class="dokk-code__find-count" aria-live="polite">
        {findQuery ? `${matches.length ? activeMatch + 1 : 0}/${matches.length}` : ''}
      </span>
      <IconButton
        icon="chevronUp"
        label="Previous match"
        size="xs"
        disabled={matches.length === 0}
        onclick={() => findNext(-1)}
      />
      <IconButton
        icon="chevronDown"
        label="Next match"
        size="xs"
        disabled={matches.length === 0}
        onclick={() => findNext(1)}
      />
    </div>
    <div class="dokk-code__actions">
      <IconButton
        icon="copy"
        label={copied ? 'Copied' : 'Copy file'}
        size="xs"
        onclick={copyAll}
      />
      <IconButton
        icon="terminal"
        label="Toggle line wrap"
        size="xs"
        pressed={wrap}
        onclick={() => (wrap = !wrap)}
      />
    </div>
  </div>

  <div class="dokk-code__scroll" bind:this={codeEl} role="group" aria-label="Code">
    {#each lines as line, index (index)}
      <div
        class="dokk-code__line"
        data-line={startLine + index}
        data-diff={diffClass(line) || undefined}
        data-highlight={highlightLine !== null && highlightLine === startLine + index}
        data-find-active={findQueryLower !== '' &&
        activeMatchLine !== undefined &&
        activeMatchLine === index
          ? true
          : undefined}
      >
        <span class="dokk-code__num" aria-hidden="true">{startLine + index}</span>
        <span class="dokk-code__text">
          {#each lineParts(line) as part, partIndex (partIndex)}
            {#if part.match}
              <mark class="dokk-code__mark">{part.text}</mark>
            {:else}
              {part.text}
            {/if}
          {/each}
          {#if index === lines.length - 1 && lines.length > 0}
            {'\n'}
          {/if}
        </span>
      </div>
    {/each}
    {#if lines.length === 0}
      <div class="dokk-code__empty">File is empty.</div>
    {/if}
  </div>

  {#if !eof}
    <div class="dokk-code__more">
      {#if loadingMore}
        <Spinner size="sm" />
        <span class="sr-only">Loading more</span>
      {:else}
        <button class="dokk-code__more-btn" type="button" onclick={onloadmore}>
          Load more
        </button>
      {/if}
    </div>
  {/if}
</div>

<style>
  .dokk-code {
    display: flex;
    flex-direction: column;
    min-height: 0;
    overflow: hidden;
    border-radius: var(--dokk-radius-lg);
    font: var(--dokk-style-code);
    color: var(--dokk-semantic-onCodeSurface);
    background: var(--dokk-semantic-codeSurface);
  }

  .dokk-code__toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dokk-spacing-sm);
    padding: var(--dokk-spacing-xs) var(--dokk-spacing-sm);
    border-bottom: var(--dokk-borderWidth-hairline) solid var(--dokk-semantic-surfaceContainerHigh);
    background: var(--dokk-semantic-codeSurface);
  }

  .dokk-code__find,
  .dokk-code__actions {
    display: flex;
    align-items: center;
    gap: var(--dokk-spacing-xs);
  }

  .dokk-code__find :global(.dokk-input-wrap) {
    width: 130px;
  }

  .dokk-code__find-count {
    min-width: 3ch;
    font: var(--dokk-style-caption);
    font-variant-numeric: tabular-nums;
    color: var(--dokk-semantic-onSurfaceMuted);
  }

  .dokk-code__scroll {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: var(--dokk-spacing-xs) 0 var(--dokk-spacing-sm);
  }

  .dokk-code__line {
    display: flex;
    min-height: var(--dokk-lineHeight-code);
    line-height: var(--dokk-lineHeight-code);
  }

  .dokk-code__line[data-diff='add'] {
    background: var(--dokk-comp-code-diff-add-bg);
  }

  .dokk-code__line[data-diff='del'] {
    background: var(--dokk-comp-code-diff-del-bg);
  }

  .dokk-code__line[data-diff='meta'] {
    color: var(--dokk-semantic-onSurfaceMuted);
    font-style: italic;
  }

  .dokk-code__line[data-highlight='true'] {
    box-shadow: inset 3px 0 0 var(--dokk-semantic-accent);
    background: var(--dokk-comp-sidebar-item-active-bg);
  }

  .dokk-code__line[data-find-active='true'] {
    box-shadow: inset 0 0 0 1px var(--dokk-comp-code-find-mark-fg);
  }

  .dokk-code__line[data-highlight='true'][data-find-active='true'] {
    box-shadow:
      inset 3px 0 0 var(--dokk-semantic-accent),
      inset 0 0 0 1px var(--dokk-comp-code-find-mark-fg);
  }

  .dokk-code__num {
    flex-shrink: 0;
    width: var(--dokk-component-codeViewer-line-number-width);
    padding: 0 var(--dokk-spacing-sm);
    text-align: right;
    font-variant-numeric: tabular-nums;
    color: var(--dokk-semantic-onSurfaceMuted);
    user-select: none;
    border-right: var(--dokk-borderWidth-hairline) solid var(--dokk-semantic-surfaceContainerHigh);
  }

  .dokk-code__text {
    flex: 1;
    min-width: 0;
    padding: 0 var(--dokk-spacing-sm);
    white-space: pre;
  }

  .dokk-code[data-wrap='true'] .dokk-code__text {
    white-space: pre-wrap;
    word-break: break-word;
  }

  .dokk-code__mark {
    margin: 0;
    padding: 0 1px;
    background: var(--dokk-comp-code-find-mark-bg);
    color: var(--dokk-comp-code-find-mark-fg);
    border-radius: var(--dokk-radius-sm);
  }

  .dokk-code__line[data-find-active='true'] .dokk-code__mark {
    outline: 1px solid var(--dokk-comp-code-find-mark-fg);
    outline-offset: 0;
  }

  .dokk-code__empty {
    padding: var(--dokk-spacing-md);
    color: var(--dokk-semantic-onSurfaceMuted);
    font: var(--dokk-style-body);
  }

  .dokk-code__more {
    display: flex;
    align-items: center;
    justify-content: center;
    padding: var(--dokk-spacing-sm);
    border-top: var(--dokk-borderWidth-hairline) solid var(--dokk-semantic-surfaceContainerHigh);
  }

  .dokk-code__more-btn {
    padding: var(--dokk-spacing-xs) var(--dokk-spacing-sm);
    border: none;
    border-radius: var(--dokk-radius-sm);
    background: var(--dokk-comp-button-ghost-bg);
    color: var(--dokk-comp-button-ghost-fg);
    font: var(--dokk-style-caption);
    cursor: pointer;
  }

  .dokk-code__more-btn:hover {
    background: var(--dokk-comp-button-ghost-hover-bg);
    color: var(--dokk-semantic-onSurface);
  }
</style>