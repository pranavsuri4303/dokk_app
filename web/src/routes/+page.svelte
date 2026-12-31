<script lang="ts">
  import AppShell from '$components/organisms/AppShell.svelte';
  import ChatView from '$components/organisms/ChatView.svelte';
  import SignInView from '$components/organisms/SignInView.svelte';
  import SettingsShell from '$components/settings/SettingsShell.svelte';
  import WorkspaceFilesPanel from '$components/files/WorkspaceFilesPanel.svelte';
  import { approvals } from '$stores/approvals.svelte';
  import { auth } from '$stores/auth.svelte';
  import { chat } from '$stores/chat.svelte';
  import { chatList } from '$stores/chatList.svelte';
  import { preferences } from '$stores/preferences.svelte';
  import { realtime } from '$stores/realtime.svelte';
  import { workspaceFiles } from '$stores/workspaceFiles.svelte';
  import { workspaceChanges } from '$stores/workspaceChanges.svelte';

  let initialized = false;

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

  function handleNewChat() {
    chat.newChat();
  }

  function handleSelectChat(id: string) {
    const summary = chatList.chats.find((item) => item.id === id);
    void chat.openChat(id, summary?.title ?? '');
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
  >
    <div class="dokk-files-layout">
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
      {#if workspaceFiles.open}
        <WorkspaceFilesPanel />
      {/if}
    </div>
    <SettingsShell />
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

<style>
  .dokk-files-layout {
    display: flex;
    flex: 1;
    height: 100%;
    min-height: 0;
    min-width: 0;
  }
</style>
