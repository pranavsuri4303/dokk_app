<script lang="ts">
  import Icon from '../atoms/Icon.svelte';
  import IconButton from '../atoms/IconButton.svelte';
  import Spinner from '../atoms/Spinner.svelte';
  import Select from '../molecules/Select.svelte';
  import DocumentPreview from './DocumentPreview.svelte';
  import FileTree from './FileTree.svelte';
  import WorkspaceChangesPanel from '../changes/WorkspaceChangesPanel.svelte';
  import { workspaceFiles } from '$stores/workspaceFiles.svelte';
  import { basename } from '$lib/files/kind';
  import type { WorkspaceFileSearchMatch } from '$lib/api/types';

  const workspaces = $derived(workspaceFiles.workspaces);
  const selectedId = $derived(workspaceFiles.selectedWorkspaceId);
  const currentPath = $derived(workspaceFiles.currentPath);
  const currentLine = $derived(workspaceFiles.currentLine);
  const searchActive = $derived(workspaceFiles.searchQuery.trim().length > 0);
  const searchMatches = $derived(workspaceFiles.searchMatches);

  const workspaceOptions = $derived(
    workspaces.map((workspace) => ({
      value: workspace.id,
      label: workspace.title
    }))
  );

  let isMobile = $state(false);
  let tab = $state<'files' | 'changes'>('files');
  let searchTimer: ReturnType<typeof setTimeout> | null = null;

  $effect(() => {
    if (!workspaceFiles.open) return;
    void workspaceFiles.ensureLoaded();
  });

  $effect(() => {
    if (!workspaceFiles.open) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') workspaceFiles.close();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  });

  $effect(() => {
    const media = window.matchMedia('(max-width: 768px)');
    const update = () => (isMobile = media.matches);
    update();
    media.addEventListener('change', update);
    return () => media.removeEventListener('change', update);
  });

  // Debounced search — re-runs whenever the query field changes.
  $effect(() => {
    const query = workspaceFiles.searchQuery;
    if (searchTimer) clearTimeout(searchTimer);
    searchTimer = setTimeout(() => {
      void workspaceFiles.search(query);
    }, 250);
  });

  function reload(): void {
    if (workspaceFiles.currentPath) {
      void workspaceFiles.loadPreview(workspaceFiles.currentPath);
    } else {
      void workspaceFiles.loadDir('');
    }
  }

  function openSearchMatch(match: WorkspaceFileSearchMatch): void {
    if (match.kind === 'directory') {
      workspaceFiles.clearSearch();
      void workspaceFiles.revealDir(match.path);
    } else {
      workspaceFiles.clearSearch();
      void workspaceFiles.openFile(match.path);
    }
  }
</script>

<aside
  class="dokk-files"
  role={isMobile ? 'dialog' : 'complementary'}
  aria-modal={isMobile ? 'true' : undefined}
  aria-label="Workspace files"
>
  <header class="dokk-files__header">
    <div class="dokk-files__title">
      <Icon name="folder" size="sm" />
      <span>Files</span>
    </div>
    <div class="dokk-files__header-actions">
      <IconButton icon="refresh" label="Reload files" size="sm" onclick={reload} />
      <IconButton
        icon="x"
        label="Close files"
        size="sm"
        onclick={() => workspaceFiles.close()}
      />
    </div>
  </header>

  <div class="dokk-files__tabs" role="group" aria-label="Inspector tabs">
    <button
      class="dokk-files__tab"
      type="button"
      aria-pressed={tab === 'files'}
      onclick={() => (tab = 'files')}
    >
      <Icon name="fileText" size="sm" />
      Files
    </button>
    <button
      class="dokk-files__tab"
      type="button"
      aria-pressed={tab === 'changes'}
      onclick={() => (tab = 'changes')}
    >
      <Icon name="code" size="sm" />
      Changes
    </button>
  </div>

  {#if tab === 'files'}
    <div class="dokk-files__workspace">
    {#if workspaceFiles.workspacesLoading && workspaces.length === 0}
      <Spinner size="sm" />
      <span class="sr-only">Loading workspaces</span>
    {:else if workspaceFiles.workspacesError}
      <span class="dokk-files__error" role="alert">{workspaceFiles.workspacesError}</span>
      <button
        class="dokk-files__retry"
        type="button"
        onclick={() => workspaceFiles.loadWorkspaces()}
      >
        Retry
      </button>
    {:else if workspaces.length === 0}
      <span class="dokk-files__empty">No workspaces available.</span>
    {:else if workspaces.length === 1}
      <span class="dokk-files__single" title={workspaces[0].path}>{workspaces[0].title}</span>
    {:else}
      <Select
        value={selectedId ?? ''}
        options={workspaceOptions}
        placeholder="Workspace"
        ariaLabel="Workspace"
        onchange={(id) => void workspaceFiles.selectWorkspace(id)}
      />
    {/if}
  </div>

  <div class="dokk-files__toolbar">
    <div class="dokk-files__search">
      <Icon name="search" size="sm" />
      <input
        class="dokk-files__search-input"
        type="search"
        placeholder="Search files"
        aria-label="Search files"
        bind:value={workspaceFiles.searchQuery}
      />
    </div>
    <label class="dokk-files__toggle">
      <input
        type="checkbox"
        checked={workspaceFiles.showHidden}
        onchange={() => void workspaceFiles.setHidden(!workspaceFiles.showHidden)}
      />
      <span>Hidden</span>
    </label>
    <label class="dokk-files__toggle">
      <input
        type="checkbox"
        checked={workspaceFiles.respectIgnore}
        onchange={() => void workspaceFiles.setRespectIgnore(!workspaceFiles.respectIgnore)}
      />
      <span>Ignore</span>
    </label>
  </div>

  <div class="dokk-files__body">
    {#if searchActive}
      <div class="dokk-files__results" aria-label="Search results">
        {#if workspaceFiles.searchLoading}
          <div class="dokk-files__state" role="status">
            <Spinner size="sm" />
            <span>Searching…</span>
          </div>
        {:else if workspaceFiles.searchError}
          <div class="dokk-files__state" role="alert">{workspaceFiles.searchError}</div>
        {:else if searchMatches.length === 0}
          <div class="dokk-files__state">No matches.</div>
        {:else}
          <ul class="dokk-files__result-list">
            {#each searchMatches as match (match.path)}
              <li>
                <button
                  class="dokk-files__result"
                  type="button"
                  onclick={() => openSearchMatch(match)}
                >
                  <Icon name={match.kind === 'directory' ? 'folder' : 'fileText'} size="sm" />
                  <span class="dokk-files__result-name">{match.name}</span>
                  <span class="dokk-files__result-path">{match.path}</span>
                </button>
              </li>
            {/each}
          </ul>
          {#if workspaceFiles.searchTruncated}
            <div class="dokk-files__state">Results truncated.</div>
          {/if}
        {/if}
      </div>
    {:else}
      <div class={['dokk-files__tree', currentPath !== null && 'has-preview']}>
        <FileTree />
      </div>
      {#if currentPath}
        <div class="dokk-files__preview">
          <div class="dokk-files__preview-header">
            <IconButton
              icon="x"
              label="Close preview"
              size="xs"
              onclick={() => workspaceFiles.closeFile()}
            />
            <span class="dokk-files__preview-name" title={currentPath}>
              {basename(currentPath)}
              {#if currentLine !== null}<span class="dokk-files__preview-line">:{currentLine}</span>{/if}
            </span>
          </div>
          <DocumentPreview />
        </div>
      {/if}
    {/if}
  </div>
  {:else}
    <WorkspaceChangesPanel
      onopenfile={(path) => {
        tab = 'files';
        void workspaceFiles.openFile(path);
      }}
    />
  {/if}

  {#if isMobile}
    <div class="dokk-files__backdrop" aria-hidden="true" onclick={() => workspaceFiles.close()}></div>
  {/if}
</aside>

<style>
  .dokk-files {
    display: flex;
    flex-direction: column;
    width: 380px;
    height: 100%;
    min-height: 0;
    background: var(--dokk-semantic-surface);
    border-left: var(--dokk-borderWidth-thin) solid var(--dokk-semantic-surfaceContainerHigh);
  }

  .dokk-files__header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dokk-spacing-sm);
    padding: var(--dokk-spacing-sm) var(--dokk-spacing-md);
    border-bottom: var(--dokk-borderWidth-thin) solid var(--dokk-semantic-surfaceContainerHigh);
  }

  .dokk-files__title {
    display: flex;
    align-items: center;
    gap: var(--dokk-spacing-sm);
    font: var(--dokk-style-bodyStrong);
    color: var(--dokk-semantic-onSurface);
  }

  .dokk-files__header-actions {
    display: flex;
    align-items: center;
    gap: var(--dokk-spacing-xs);
  }

  .dokk-files__tabs {
    display: flex;
    align-items: center;
    gap: var(--dokk-spacing-xs);
    padding: var(--dokk-spacing-xs) var(--dokk-spacing-md);
    border-bottom: var(--dokk-borderWidth-thin) solid var(--dokk-semantic-surfaceContainerHigh);
  }

  .dokk-files__tab {
    display: inline-flex;
    align-items: center;
    gap: var(--dokk-spacing-xs);
    height: var(--dokk-controlSize-sm-height);
    padding: 0 var(--dokk-controlSize-sm-padding-x);
    border: none;
    border-radius: var(--dokk-radius-sm);
    background: transparent;
    color: var(--dokk-semantic-onSurfaceSecondary);
    font: var(--dokk-style-caption);
    cursor: pointer;
  }

  .dokk-files__tab:hover {
    background: var(--dokk-comp-button-ghost-hover-bg);
    color: var(--dokk-semantic-onSurface);
  }

  .dokk-files__tab[aria-pressed='true'] {
    background: var(--dokk-comp-sidebar-item-active-bg);
    color: var(--dokk-semantic-onSurface);
    font-weight: var(--dokk-font-weight-semibold);
  }

  .dokk-files__tab :global(.dokk-icon) {
    color: var(--dokk-semantic-onSurfaceMuted);
  }

  .dokk-files__tab[aria-pressed='true'] :global(.dokk-icon) {
    color: var(--dokk-semantic-onSurface);
  }

  .dokk-files__workspace {
    display: flex;
    align-items: center;
    gap: var(--dokk-spacing-sm);
    min-height: var(--dokk-controlSize-sm-height);
    padding: var(--dokk-spacing-xs) var(--dokk-spacing-md);
    border-bottom: var(--dokk-borderWidth-thin) solid var(--dokk-semantic-surfaceContainerHigh);
  }

  .dokk-files__workspace :global(.dokk-select__trigger) {
    min-width: 0;
    width: 100%;
  }

  .dokk-files__single {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font: var(--dokk-style-caption);
    color: var(--dokk-semantic-onSurfaceSecondary);
  }

  .dokk-files__empty,
  .dokk-files__error {
    font: var(--dokk-style-caption);
    color: var(--dokk-semantic-onSurfaceMuted);
  }

  .dokk-files__error {
    color: var(--dokk-color-danger-400);
  }

  .dokk-files__retry {
    padding: var(--dokk-spacing-xs) var(--dokk-spacing-sm);
    border: none;
    border-radius: var(--dokk-radius-sm);
    background: var(--dokk-comp-button-ghost-bg);
    color: var(--dokk-semantic-onSurface);
    font: var(--dokk-style-caption);
    cursor: pointer;
  }

  .dokk-files__toolbar {
    display: flex;
    align-items: center;
    gap: var(--dokk-spacing-sm);
    padding: var(--dokk-spacing-xs) var(--dokk-spacing-md);
    border-bottom: var(--dokk-borderWidth-thin) solid var(--dokk-semantic-surfaceContainerHigh);
  }

  .dokk-files__search {
    position: relative;
    display: flex;
    align-items: center;
    flex: 1;
    min-width: 0;
  }

  .dokk-files__search :global(.dokk-icon) {
    position: absolute;
    left: var(--dokk-spacing-sm);
    color: var(--dokk-comp-input-placeholder-fg);
    pointer-events: none;
  }

  .dokk-files__search-input {
    width: 100%;
    height: var(--dokk-controlSize-xs-height);
    padding: 0 var(--dokk-spacing-sm) 0
      calc(var(--dokk-spacing-sm) + var(--dokk-iconSize-sm) + var(--dokk-spacing-xs));
    border-radius: var(--dokk-radius-sm);
    border: var(--dokk-borderWidth-thin) solid var(--dokk-comp-input-border);
    background: var(--dokk-comp-input-bg);
    color: var(--dokk-comp-input-fg);
    font: var(--dokk-style-caption);
    outline: none;
  }

  .dokk-files__search-input:focus {
    border-color: var(--dokk-comp-input-focus-border);
  }

  .dokk-files__search-input::placeholder {
    color: var(--dokk-comp-input-placeholder-fg);
  }

  .dokk-files__toggle {
    display: inline-flex;
    align-items: center;
    gap: var(--dokk-spacing-xs);
    font: var(--dokk-style-caption);
    color: var(--dokk-semantic-onSurfaceSecondary);
    cursor: pointer;
    white-space: nowrap;
  }

  .dokk-files__toggle input {
    accent-color: var(--dokk-semantic-accent);
    margin: 0;
  }

  .dokk-files__body {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .dokk-files__tree {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }

  .dokk-files__tree.has-preview {
    flex: 0 0 40%;
    border-bottom: var(--dokk-borderWidth-thin) solid var(--dokk-semantic-surfaceContainerHigh);
  }

  .dokk-files__preview {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .dokk-files__preview-header {
    display: flex;
    align-items: center;
    gap: var(--dokk-spacing-xs);
    padding: var(--dokk-spacing-xs) var(--dokk-spacing-sm);
    border-bottom: var(--dokk-borderWidth-thin) solid var(--dokk-semantic-surfaceContainerHigh);
    flex-shrink: 0;
  }

  .dokk-files__preview-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font: var(--dokk-style-caption);
    color: var(--dokk-semantic-onSurface);
  }

  .dokk-files__preview-line {
    color: var(--dokk-semantic-onSurfaceMuted);
  }

  .dokk-files__results {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }

  .dokk-files__result-list {
    list-style: none;
    margin: 0;
    padding: var(--dokk-spacing-xs);
  }

  .dokk-files__result {
    display: flex;
    align-items: center;
    gap: var(--dokk-spacing-sm);
    width: 100%;
    padding: var(--dokk-spacing-xs) var(--dokk-spacing-sm);
    border: none;
    border-radius: var(--dokk-radius-sm);
    background: transparent;
    color: var(--dokk-semantic-onSurfaceSecondary);
    font: var(--dokk-style-caption);
    text-align: left;
    cursor: pointer;
  }

  .dokk-files__result:hover {
    background: var(--dokk-comp-sidebar-item-hover-bg);
    color: var(--dokk-semantic-onSurface);
  }

  .dokk-files__result :global(.dokk-icon) {
    flex-shrink: 0;
    color: var(--dokk-semantic-onSurfaceMuted);
  }

  .dokk-files__result-name {
    flex-shrink: 0;
  }

  .dokk-files__result-path {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--dokk-semantic-onSurfaceMuted);
  }

  .dokk-files__state {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--dokk-spacing-sm);
    padding: var(--dokk-spacing-lg);
    color: var(--dokk-semantic-onSurfaceMuted);
    font: var(--dokk-style-caption);
    text-align: center;
  }

  .dokk-files__backdrop {
    display: none;
  }

  @media (max-width: 768px) {
    .dokk-files {
      position: fixed;
      top: 0;
      right: 0;
      bottom: 0;
      width: min(100%, 420px);
      z-index: var(--dokk-zIndex-modal);
      border-left: var(--dokk-borderWidth-thin) solid var(--dokk-semantic-surfaceContainerHigh);
      box-shadow: var(--dokk-elevation-shadow-level3);
    }

    .dokk-files__backdrop {
      display: block;
      position: fixed;
      inset: 0;
      z-index: calc(var(--dokk-zIndex-modal) - 1);
      background: color-mix(
        in srgb,
        var(--dokk-color-neutral-1000) calc(var(--dokk-opacity-overlay) * 100%),
        transparent
      );
    }
  }
</style>
