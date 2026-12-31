<script lang="ts">
  import ChatHeader from './ChatHeader.svelte';
  import ChatTranscript from './ChatTranscript.svelte';
  import ChatComposerDock from './ChatComposerDock.svelte';
  import type { AppMessage, ApprovalView, ModelSummary } from '$lib/api/types';

  type ChatViewStatus = 'ready' | 'loading' | 'error';
  type ChatThreadMessage = AppMessage & { reasoning?: string };

  let {
    title,
    messages,
    status,
    error,
    streaming,
    models,
    selectedModelId,
    modelsLoading = false,
    modelsError = null,
    approvals = [],
    decidingApprovalId = null,
    permissionMode = 'supervised',
    filesOpen = false,
    onmodelchange,
    onsend,
    onstop,
    onretry,
    onretrymodels,
    onopenproviders,
    onapprove,
    onreject,
    onpermissionmodechange,
    ontogglefiles,
    onopenfile,
  }: {
    title: string;
    messages: ChatThreadMessage[];
    status: ChatViewStatus;
    error: string | null;
    streaming: boolean;
    models: ModelSummary[];
    selectedModelId: string;
    modelsLoading?: boolean;
    modelsError?: string | null;
    approvals?: ApprovalView[];
    decidingApprovalId?: string | null;
    permissionMode?: string;
    filesOpen?: boolean;
    onmodelchange: (id: string) => void;
    onsend: (text: string) => void;
    onstop: () => void;
    onretry: () => void;
    onretrymodels?: () => void;
    onopenproviders?: () => void;
    onapprove?: (id: string) => void;
    onreject?: (id: string) => void;
    onpermissionmodechange?: (mode: string) => void;
    ontogglefiles?: () => void;
    onopenfile?: (path: string, line: number | null) => void;
  } = $props();

  const hero = $derived(
    status === 'ready' && messages.length === 0 && !streaming,
  );
</script>

<section
  class="dokk-chat"
  data-phase={hero ? 'hero' : 'active'}
  aria-labelledby="dokk-chat-title"
>
  <ChatHeader
    {title}
    {models}
    {selectedModelId}
    {modelsLoading}
    {modelsError}
    {streaming}
    {permissionMode}
    {filesOpen}
    {onmodelchange}
    {onretrymodels}
    {onopenproviders}
    {onpermissionmodechange}
    {ontogglefiles}
  />
  <div class="dokk-chat__body">
    <ChatTranscript
      {messages}
      {status}
      {error}
      {streaming}
      {hero}
      {onretry}
      {onopenfile}
    />
    <ChatComposerDock
      {approvals}
      {decidingApprovalId}
      disabled={status !== 'ready' || !selectedModelId}
      {streaming}
      {hero}
      {onsend}
      {onstop}
      {onapprove}
      {onreject}
    />
  </div>
</section>

<style>
  .dokk-chat {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 0;
    height: 100%;
    container-type: inline-size;
    --dokk-chat-content-width: clamp(
      var(--dokk-layout-content-minWidth),
      calc(100cqw * var(--dokk-layout-content-widthRatio)),
      var(--dokk-layout-content-maxWidth)
    );
    --dokk-chat-composer-width: calc(
      var(--dokk-chat-content-width) + var(--dokk-layout-composer-cardExtra)
    );
  }

  .dokk-chat__body {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 0;
  }

  .dokk-chat[data-phase='hero'] .dokk-chat__body {
    justify-content: center;
    gap: var(--dokk-spacing-md);
    padding: 0 var(--dokk-spacing-xl) var(--dokk-spacing-xxl);
  }
</style>
