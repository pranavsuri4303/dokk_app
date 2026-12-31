<script lang="ts">
  import { onMount } from 'svelte';
  import AppShell from '$components/organisms/AppShell.svelte';
  import ChatView from '$components/organisms/ChatView.svelte';
  import SignInView from '$components/organisms/SignInView.svelte';
  import SettingsShell from '$components/settings/SettingsShell.svelte';
  import SettingsAppearanceSection from '$components/settings/SettingsAppearanceSection.svelte';
  import ProvidersPanel from '$components/settings/ProvidersPanel.svelte';
  import WorkspaceFilesPanel from '$components/files/WorkspaceFilesPanel.svelte';
  import WorkspaceChangesPanel from '$components/changes/WorkspaceChangesPanel.svelte';
  import type { FileTreeDir } from '$components/files/FileTree.svelte';
  import type { DocumentPreviewState } from '$components/files/DocumentPreview.svelte';
  import { approvals } from '$stores/approvals.svelte';
  import { auth } from '$stores/auth.svelte';
  import { chat } from '$stores/chat.svelte';
  import { chatList } from '$stores/chatList.svelte';
  import { connections } from '$stores/connections.svelte';
  import { preferences, SETTINGS_SECTIONS } from '$stores/preferences.svelte';
  import { realtime } from '$stores/realtime.svelte';
  import { workspaceFiles } from '$stores/workspaceFiles.svelte';
  import { workspaceChanges } from '$stores/workspaceChanges.svelte';
  import { presetById } from '$lib/providers/catalog';
  import type { WorkspaceFileSearchMatch } from '$lib/api/types';

  let initialized = false;
  let filesTab = $state<'files' | 'changes'>('files');
  let filesSearchDraft = $state('');
  let filesSearchTimer: ReturnType<typeof setTimeout> | null = null;
  let confirmingConnectionId = $state<string | null>(null);

  $effect(() => {
    const status = auth.status;
    if (status === 'signedIn' && !initialized) {
      initialized = true;
      void chatList.load();
      void chat.loadModels();
      void approvals.load();
      void realtime.connect().catch(() => undefined);
    } else if (status !== 'signedIn' && initialized) {
      initialized = false;
      realtime.disconnect();
      chatList.reset();
      chat.reset();
      approvals.reset();
      workspaceFiles.reset();
      workspaceChanges.reset();
    }
  });

  $effect(() => {
    if (preferences.settingsOpen && preferences.section === 'providers') {
      void connections.load();
    }
  });

  $effect(() => {
    if (!workspaceFiles.open) return;
    void workspaceFiles.ensureLoaded();
  });

  $effect(() => {
    if (filesTab !== 'changes') return;
    if (!workspaceFiles.selectedWorkspaceId) return;
    void workspaceChanges.refresh();
  });

  $effect(() => {
    const query = filesSearchDraft;
    if (filesSearchTimer) clearTimeout(filesSearchTimer);
    filesSearchTimer = setTimeout(() => {
      void workspaceFiles.search(query);
    }, 250);
  });

  onMount(() => {
    preferences.mountHashSync();
    return () => preferences.unmountHashSync();
  });

  function handleNewChat() {
    chat.newChat();
  }

  function handleSelectChat(id: string) {
    const summary = chatList.chats.find((item) => item.id === id);
    void chat.openChat(id, summary?.title ?? '');
  }

  const fileTreeDirs = $derived.by(() => {
    const out: Record<string, FileTreeDir> = {};
    for (const [path, state] of Object.entries(workspaceFiles.dirs)) {
      out[path] = { entries: state.entries, expanded: state.expanded };
    }
    return out;
  });

  const fileTreeRoot = $derived(workspaceFiles.dirs['']);
  const fileTreeLoading = $derived(!fileTreeRoot || fileTreeRoot.loading);
  const fileTreeError = $derived(fileTreeRoot?.error ?? null);
  const filesPreview = $derived(workspaceFiles.preview as DocumentPreviewState);

  const discoveryConnection = $derived(
    connections.discovery
      ? connections.connections.find(
          (item) => item.id === connections.discovery?.connectionId,
        )
      : undefined,
  );

  const editingConnection = $derived(
    connections.editingId
      ? connections.connections.find(
          (item) => item.id === connections.editingId,
        )
      : undefined,
  );

  function reloadFiles(): void {
    if (workspaceFiles.currentPath) {
      void workspaceFiles.loadPreview(workspaceFiles.currentPath);
    } else {
      void workspaceFiles.loadDir('');
    }
  }

  function openSearchMatch(match: WorkspaceFileSearchMatch): void {
    filesSearchDraft = '';
    if (match.kind === 'directory') {
      workspaceFiles.clearSearch();
      void workspaceFiles.revealDir(match.path);
    } else {
      workspaceFiles.clearSearch();
      void workspaceFiles.openFile(match.path);
    }
  }

  function applyPreset(id: string): void {
    const preset = presetById(id);
    if (!preset) return;
    connections.presetId = id;
    connections.url = preset.baseUrl;
    connections.prefix = preset.kind === 'ollama' ? '' : preset.id;
  }
</script>

{#if auth.status === 'signedIn'}
  <AppShell
    chats={chatList.visible}
    activeChatId={chat.activeChatId ?? ''}
    onnewchat={handleNewChat}
    onselectchat={handleSelectChat}
    onsearch={(query) => (chatList.query = query)}
    chatsLoading={chatList.state === 'loading'}
    chatsError={chatList.error}
    onretrychats={() => void chatList.load()}
    userName={auth.user?.name ?? ''}
    onsignout={() => auth.signOut()}
    onsettings={() => preferences.openSettings('appearance')}
    rightOpen={workspaceFiles.open}
  >
    {#snippet right()}
      {#if workspaceFiles.open}
        <WorkspaceFilesPanel
          workspaces={workspaceFiles.workspaces}
          selectedId={workspaceFiles.selectedWorkspaceId ?? ''}
          workspacesLoading={workspaceFiles.workspacesLoading}
          workspacesError={workspaceFiles.workspacesError}
          searchQuery={filesSearchDraft}
          showHidden={workspaceFiles.showHidden}
          respectIgnore={workspaceFiles.respectIgnore}
          searchActive={filesSearchDraft.trim().length > 0}
          searchMatches={workspaceFiles.searchMatches}
          searchLoading={workspaceFiles.searchLoading}
          searchError={workspaceFiles.searchError}
          searchTruncated={workspaceFiles.searchTruncated}
          dirs={fileTreeDirs}
          treeLoading={fileTreeLoading}
          treeError={fileTreeError}
          currentPath={workspaceFiles.currentPath}
          currentLine={workspaceFiles.currentLine}
          preview={filesPreview}
          stat={workspaceFiles.stat}
          tab={filesTab}
          onreload={reloadFiles}
          onclose={() => workspaceFiles.close()}
          onselectworkspace={(id) => void workspaceFiles.selectWorkspace(id)}
          onretryworkspaces={() => void workspaceFiles.loadWorkspaces()}
          onsearch={(query) => (filesSearchDraft = query)}
          onhiddenchange={(value) => void workspaceFiles.setHidden(value)}
          onignorechange={(value) =>
            void workspaceFiles.setRespectIgnore(value)}
          onopensearchmatch={openSearchMatch}
          onopenfile={(path) => void workspaceFiles.openFile(path)}
          ontoggledir={(path) => void workspaceFiles.toggleDir(path)}
          onretrytree={() => void workspaceFiles.loadDir('')}
          onclosefile={() => workspaceFiles.closeFile()}
          onretrypreview={() => {
            if (workspaceFiles.currentPath) {
              void workspaceFiles.loadPreview(workspaceFiles.currentPath);
            }
          }}
          onloadmore={() => void workspaceFiles.loadMore()}
          ontabchange={(tab) => (filesTab = tab)}
        >
          {#snippet changes()}
            <WorkspaceChangesPanel
              workspaceSelected={workspaceFiles.selectedWorkspaceId !== null}
              changes={workspaceChanges.changes}
              loading={workspaceChanges.loading}
              error={workspaceChanges.error}
              selectedPath={workspaceChanges.selectedPath}
              diff={workspaceChanges.diff}
              diffLoading={workspaceChanges.diffLoading}
              diffError={workspaceChanges.diffError}
              includeUntracked={workspaceChanges.includeUntracked}
              onrefresh={() => void workspaceChanges.refresh()}
              onopendiff={(path) => void workspaceChanges.openDiff(path)}
              onclosediff={() => workspaceChanges.closeDiff()}
              onuntrackedchange={(value) =>
                void workspaceChanges.setIncludeUntracked(value)}
              onopenfile={(path) => {
                filesTab = 'files';
                void workspaceFiles.openFile(path);
              }}
            />
          {/snippet}
        </WorkspaceFilesPanel>
      {/if}
    {/snippet}
    <ChatView
      title={chat.title}
      messages={chat.messages}
      status={chat.state}
      error={chat.error}
      streaming={chat.streaming}
      models={chat.models}
      selectedModelId={chat.selectedModelId}
      modelsLoading={chat.modelsLoading}
      modelsError={chat.modelsError}
      onmodelchange={(id) => (chat.selectedModelId = id)}
      permissionMode={chat.permissionMode}
      onpermissionmodechange={(mode) => (chat.permissionMode = mode)}
      onsend={(text) => chat.send(text)}
      onstop={() => chat.stop()}
      onretry={() => void chat.retryOpen()}
      onretrymodels={() => void chat.loadModels()}
      onopenproviders={() => preferences.openSettings('providers')}
      approvals={approvals.pending}
      decidingApprovalId={approvals.decidingId}
      onapprove={(id) => void approvals.decide(id, 'allowed-once')}
      onreject={(id) => void approvals.decide(id, 'rejected')}
      filesOpen={workspaceFiles.open}
      ontogglefiles={() => (workspaceFiles.open = !workspaceFiles.open)}
      onopenfile={(path, line) => void workspaceFiles.openFile(path, line)}
    />
    <SettingsShell
      bind:open={preferences.settingsOpen}
      density={preferences.density}
      sections={[...SETTINGS_SECTIONS]}
      section={preferences.section}
      onselectsection={(id) => {
        if (id === 'appearance' || id === 'providers')
          preferences.selectSection(id);
      }}
      onclose={() => {
        connections.closePanel();
        preferences.closeSettings();
      }}
    >
      {#snippet appearance()}
        <SettingsAppearanceSection
          density={preferences.density}
          ondensitychange={(value) => {
            if (value === 'compact' || value === 'comfortable') {
              preferences.applyDensity(value);
            }
          }}
        />
      {/snippet}
      {#snippet providers()}
        <ProvidersPanel
          embedded
          connections={connections.connections}
          state={connections.state}
          error={connections.error}
          formOpen={connections.formOpen}
          editing={connections.editingId !== null}
          presetId={connections.presetId}
          bind:label={connections.label}
          bind:url={connections.url}
          bind:apiKey={connections.key}
          bind:prefix={connections.prefix}
          formError={connections.formError}
          saving={connections.formState === 'saving'}
          editingHasKey={editingConnection?.has_key === true}
          {discoveryConnection}
          discoveryModels={connections.discovery?.models ?? []}
          discoveryState={connections.discovery?.state ?? 'loading'}
          discoveryError={connections.discovery?.error ?? null}
          discoveryTruncated={connections.discovery?.truncated === true}
          selected={connections.selected}
          bind:discoveryPrefix={connections.discoveryPrefix}
          addError={connections.addError}
          adding={connections.adding}
          discoveringId={connections.discoveringId}
          deletingId={connections.deletingId}
          bind:confirmingId={confirmingConnectionId}
          modelIdFor={(id) =>
            discoveryConnection
              ? connections.modelIdFor(discoveryConnection, id)
              : id}
          onretry={() => void connections.load()}
          onfetch={(connection) => void connections.fetchModels(connection)}
          onedit={(connection) => connections.openEdit(connection)}
          onrequestdelete={(id) => (confirmingConnectionId = id)}
          onconfirmdelete={(connection) => void connections.remove(connection)}
          oncreate={() => connections.openCreate('openai')}
          onpresetchange={applyPreset}
          onclearkey={() => {
            if (editingConnection) void connections.clearKey(editingConnection);
          }}
          oncancelform={() => connections.closeForm()}
          onsaveform={() => void connections.saveForm()}
          onclosediscovery={() => connections.closeDiscovery()}
          onretrydiscovery={() => {
            if (discoveryConnection)
              void connections.fetchModels(discoveryConnection);
          }}
          ontogglemodel={(id) => connections.toggleSelected(id)}
          onselectall={() => connections.selectAll()}
          onclearselection={() => connections.clearSelection()}
          onaddmodels={() => {
            if (discoveryConnection)
              void connections.addSelectedModels(discoveryConnection);
          }}
        />
      {/snippet}
    </SettingsShell>
  </AppShell>
{:else}
  <SignInView
    status={auth.status}
    error={auth.error}
    onsignin={(email, password) => auth.signIn(email, password)}
    onsignup={(email, name, password) => auth.signUp(email, name, password)}
    onclearerror={() => auth.clearError()}
  />
{/if}
