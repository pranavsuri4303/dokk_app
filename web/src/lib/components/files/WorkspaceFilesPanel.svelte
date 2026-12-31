<script lang="ts">
  import FileTree, { type FileTreeDir } from './FileTree.svelte';
  import WorkspaceFilesHeader from './WorkspaceFilesHeader.svelte';
  import WorkspaceFilesTabs from './WorkspaceFilesTabs.svelte';
  import WorkspaceFilesToolbar from './WorkspaceFilesToolbar.svelte';
  import WorkspaceFilesSearchResults from './WorkspaceFilesSearchResults.svelte';
  import WorkspaceFilesPreview from './WorkspaceFilesPreview.svelte';
  import type { DocumentPreviewState } from './DocumentPreview.svelte';
  import type {
    WorkspaceFileSearchMatch,
    WorkspaceFileStat,
    WorkspaceView,
  } from '$lib/api/types';

  let {
    workspaces = [],
    selectedId = '',
    workspacesLoading = false,
    workspacesError = null,
    searchQuery = '',
    showHidden = false,
    respectIgnore = false,
    searchActive = false,
    searchMatches = [],
    searchLoading = false,
    searchError = null,
    searchTruncated = false,
    dirs = {},
    treeLoading = false,
    treeError = null,
    currentPath = null,
    currentLine = null,
    preview = { status: 'idle' },
    stat = null,
    tab = 'files',
    changes,
    onreload,
    onclose,
    onselectworkspace,
    onretryworkspaces,
    onsearch,
    onhiddenchange,
    onignorechange,
    onopensearchmatch,
    onopenfile,
    ontoggledir,
    onretrytree,
    onclosefile,
    onretrypreview,
    onloadmore,
    ontabchange,
  }: {
    workspaces?: WorkspaceView[];
    selectedId?: string;
    workspacesLoading?: boolean;
    workspacesError?: string | null;
    searchQuery?: string;
    showHidden?: boolean;
    respectIgnore?: boolean;
    searchActive?: boolean;
    searchMatches?: WorkspaceFileSearchMatch[];
    searchLoading?: boolean;
    searchError?: string | null;
    searchTruncated?: boolean;
    dirs?: Record<string, FileTreeDir>;
    treeLoading?: boolean;
    treeError?: string | null;
    currentPath?: string | null;
    currentLine?: number | null;
    preview?: DocumentPreviewState;
    stat?: WorkspaceFileStat | null;
    tab?: 'files' | 'changes';
    changes?: import('svelte').Snippet;
    onreload?: () => void;
    onclose?: () => void;
    onselectworkspace?: (id: string) => void;
    onretryworkspaces?: () => void;
    onsearch?: (query: string) => void;
    onhiddenchange?: (value: boolean) => void;
    onignorechange?: (value: boolean) => void;
    onopensearchmatch?: (match: WorkspaceFileSearchMatch) => void;
    onopenfile?: (path: string) => void;
    ontoggledir?: (path: string) => void;
    onretrytree?: () => void;
    onclosefile?: () => void;
    onretrypreview?: () => void;
    onloadmore?: () => void;
    ontabchange?: (tab: 'files' | 'changes') => void;
  } = $props();

  let isMobile = $state(false);

  $effect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') onclose?.();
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
</script>

<aside
  class="dokk-files"
  role={isMobile ? 'dialog' : 'complementary'}
  aria-modal={isMobile ? 'true' : undefined}
  aria-label="Workspace files"
>
  <WorkspaceFilesHeader {onreload} {onclose} />
  <WorkspaceFilesTabs {tab} {ontabchange} />

  {#if tab === 'files'}
    <WorkspaceFilesToolbar
      {workspaces}
      {selectedId}
      {workspacesLoading}
      {workspacesError}
      {searchQuery}
      {showHidden}
      {respectIgnore}
      {onselectworkspace}
      {onretryworkspaces}
      {onsearch}
      {onhiddenchange}
      {onignorechange}
    />

    <div class="dokk-files__body">
      {#if searchActive}
        <WorkspaceFilesSearchResults
          matches={searchMatches}
          loading={searchLoading}
          error={searchError}
          truncated={searchTruncated}
          onopen={onopensearchmatch}
        />
      {:else}
        <div
          class={['dokk-files__tree', currentPath !== null && 'has-preview']}
        >
          <FileTree
            {dirs}
            {currentPath}
            loading={treeLoading}
            error={treeError}
            {onopenfile}
            {ontoggledir}
            onretry={onretrytree}
          />
        </div>
        {#if currentPath}
          <WorkspaceFilesPreview
            path={currentPath}
            line={currentLine}
            {preview}
            {stat}
            onclose={onclosefile}
            onretry={onretrypreview}
            {onloadmore}
          />
        {/if}
      {/if}
    </div>
  {:else}
    {@render changes?.()}
  {/if}

  {#if isMobile}
    <div
      class="dokk-files__backdrop"
      aria-hidden="true"
      onclick={onclose}
    ></div>
  {/if}
</aside>

<style>
  .dokk-files {
    display: flex;
    flex-direction: column;
    width: 100%;
    height: 100%;
    min-height: 0;
    background: var(--dokk-semantic-surface);
    border-left: var(--dokk-hairline-width) solid
      var(--dokk-semantic-surfaceContainerHigh);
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
    border-bottom: var(--dokk-borderWidth-thin) solid
      var(--dokk-semantic-surfaceContainerHigh);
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
      width: 100%;
      z-index: var(--dokk-zIndex-modal);
      border-left: var(--dokk-hairline-width) solid
        var(--dokk-semantic-surfaceContainerHigh);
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
