<script lang="ts">
  import Icon from '../atoms/Icon.svelte';
  import Spinner from '../atoms/Spinner.svelte';
  import { workspaceFiles } from '$stores/workspaceFiles.svelte';
  import type { WorkspaceFileEntry } from '$lib/api/types';

  interface Row {
    entry: WorkspaceFileEntry;
    depth: number;
  }

  const rows = $derived.by<Row[]>(() => {
    const out: Row[] = [];
    const walk = (path: string, depth: number) => {
      const state = workspaceFiles.dirs[path];
      if (!state) return;
      for (const entry of state.entries) {
        out.push({ entry, depth });
        if (
          entry.kind === 'directory' &&
          workspaceFiles.dirs[entry.path]?.expanded
        ) {
          walk(entry.path, depth + 1);
        }
      }
    };
    walk('', 0);
    return out;
  });

  const root = $derived(workspaceFiles.dirs['']);
  const rootLoading = $derived(!root || root.loading);
  const rootError = $derived(root?.error ?? null);

  function isExpanded(path: string): boolean {
    return workspaceFiles.dirs[path]?.expanded ?? false;
  }

  function handleClick(entry: WorkspaceFileEntry): void {
    if (entry.kind === 'directory') {
      void workspaceFiles.toggleDir(entry.path);
    } else {
      void workspaceFiles.openFile(entry.path);
    }
  }

  function focusRow(index: number): void {
    const el = document.getElementById(`dokk-tree-row-${index}`);
    el?.focus();
  }

  function handleKeydown(event: KeyboardEvent, index: number): void {
    if (event.key === 'ArrowDown') {
      event.preventDefault();
      focusRow(index + 1);
    } else if (event.key === 'ArrowUp') {
      event.preventDefault();
      focusRow(index - 1);
    } else if (event.key === 'Home') {
      event.preventDefault();
      focusRow(0);
    } else if (event.key === 'End') {
      event.preventDefault();
      focusRow(rows.length - 1);
    }
  }
</script>

{#if rootLoading}
  <div class="dokk-file-tree__state" role="status">
    <Spinner size="sm" />
    <span>Loading files…</span>
  </div>
{:else if rootError}
  <div class="dokk-file-tree__state" role="alert">
    <Icon name="alertTriangle" size="sm" />
    <span>{rootError}</span>
    <button class="dokk-file-tree__retry" type="button" onclick={() => workspaceFiles.loadDir('')}>
      Retry
    </button>
  </div>
{:else if rows.length === 0}
  <div class="dokk-file-tree__state">This workspace has no files.</div>
{:else}
  <ul class="dokk-file-tree" role="tree" aria-label="Workspace files">
    {#each rows as row, index (row.entry.path)}
      <li role="none">
        <button
          id={`dokk-tree-row-${index}`}
          class="dokk-file-tree__row"
          type="button"
          role="treeitem"
          aria-level={row.depth + 1}
          aria-expanded={row.entry.kind === 'directory' ? isExpanded(row.entry.path) : undefined}
          aria-selected={workspaceFiles.currentPath === row.entry.path ? 'true' : 'false'}
          aria-current={workspaceFiles.currentPath === row.entry.path ? 'true' : undefined}
          style:--depth={row.depth}
          onclick={() => handleClick(row.entry)}
          onkeydown={(event) => handleKeydown(event, index)}
        >
          {#if row.entry.kind === 'directory'}
            <Icon name={isExpanded(row.entry.path) ? 'chevronDown' : 'chevronRight'} size="sm" />
            <Icon name="folder" size="sm" />
          {:else}
            <span class="dokk-file-tree__spacer" aria-hidden="true"></span>
            <Icon name="fileText" size="sm" />
          {/if}
          <span class="dokk-file-tree__name">{row.entry.name}</span>
        </button>
      </li>
    {/each}
  </ul>
{/if}

<style>
  .dokk-file-tree {
    list-style: none;
    margin: 0;
    padding: var(--dokk-spacing-xs);
  }

  .dokk-file-tree__row {
    display: flex;
    align-items: center;
    gap: var(--dokk-spacing-xs);
    width: 100%;
    height: var(--dokk-controlSize-sm-height);
    padding: 0 var(--dokk-spacing-sm);
    padding-left: calc(
      var(--dokk-spacing-sm) + var(--depth, 0) * var(--dokk-spacing-lg)
    );
    border: none;
    border-radius: var(--dokk-radius-sm);
    background: transparent;
    color: var(--dokk-semantic-onSurfaceSecondary);
    font: var(--dokk-style-caption);
    text-align: left;
    cursor: pointer;
  }

  .dokk-file-tree__row:hover {
    background: var(--dokk-comp-sidebar-item-hover-bg);
    color: var(--dokk-semantic-onSurface);
  }

  .dokk-file-tree__row[aria-current='true'] {
    background: var(--dokk-comp-sidebar-item-active-bg);
    color: var(--dokk-semantic-onSurface);
  }

  .dokk-file-tree__row :global(.dokk-icon) {
    flex-shrink: 0;
    color: var(--dokk-semantic-onSurfaceMuted);
  }

  .dokk-file-tree__spacer {
    width: var(--dokk-iconSize-sm);
    flex-shrink: 0;
  }

  .dokk-file-tree__name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .dokk-file-tree__state {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--dokk-spacing-sm);
    padding: var(--dokk-spacing-lg);
    color: var(--dokk-semantic-onSurfaceMuted);
    font: var(--dokk-style-caption);
    text-align: center;
  }

  .dokk-file-tree__retry {
    padding: var(--dokk-spacing-xs) var(--dokk-spacing-sm);
    border: none;
    border-radius: var(--dokk-radius-sm);
    background: var(--dokk-comp-button-ghost-bg);
    color: var(--dokk-semantic-onSurface);
    font: var(--dokk-style-caption);
    cursor: pointer;
  }

  .dokk-file-tree__retry:hover {
    background: var(--dokk-comp-button-ghost-hover-bg);
  }
</style>
