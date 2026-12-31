<script lang="ts">
  import Button from '../atoms/Button.svelte';
  import IconButton from '../atoms/IconButton.svelte';
  import Spinner from '../atoms/Spinner.svelte';
  import ModelPicker from '../molecules/ModelPicker.svelte';
  import Select from '../molecules/Select.svelte';
  import type { ModelSummary } from '$lib/api/types';

  let {
    title,
    models,
    selectedModelId,
    modelsLoading = false,
    modelsError = null,
    streaming = false,
    permissionMode = 'supervised',
    filesOpen = false,
    onmodelchange,
    onretrymodels,
    onopenproviders,
    onpermissionmodechange,
    ontogglefiles,
  }: {
    title: string;
    models: ModelSummary[];
    selectedModelId: string;
    modelsLoading?: boolean;
    modelsError?: string | null;
    streaming?: boolean;
    permissionMode?: string;
    filesOpen?: boolean;
    onmodelchange: (id: string) => void;
    onretrymodels?: () => void;
    onopenproviders?: () => void;
    onpermissionmodechange?: (mode: string) => void;
    ontogglefiles?: () => void;
  } = $props();

  const modeOptions = [
    { value: 'supervised', label: 'Supervised' },
    { value: 'auto-accept-edits', label: 'Auto-accept edits' },
    { value: 'auto', label: 'Auto' },
    { value: 'full-access', label: 'Full access' },
  ];

  const selectedModelName = $derived(
    models.find((model) => model.id === selectedModelId)?.name ||
      models.find((model) => model.id === selectedModelId)?.id ||
      'Model',
  );
</script>

<header class="dokk-chat-header">
  <h1 id="dokk-chat-title" class="dokk-chat-header__title">
    {title || 'New chat'}
  </h1>
  <div class="dokk-chat-header__controls">
    <div class="dokk-chat-header__model">
      {#if modelsError && models.length === 0}
        <span class="dokk-chat-header__model-error" role="alert"
          >Models unavailable</span
        >
        {#if onretrymodels}
          <Button variant="ghost" size="sm" onclick={onretrymodels}
            >Retry</Button
          >
        {/if}
      {:else if modelsLoading && models.length === 0}
        <Spinner size="sm" />
        <span class="sr-only">Loading models</span>
      {:else if models.length === 0}
        <span class="dokk-chat-header__model-hint" role="status">No models</span
        >
        {#if onopenproviders}
          <Button variant="ghost" size="sm" onclick={onopenproviders}
            >Providers</Button
          >
        {/if}
        {#if onretrymodels}
          <Button variant="ghost" size="sm" onclick={onretrymodels}
            >Refresh</Button
          >
        {/if}
      {:else}
        <ModelPicker
          value={selectedModelId}
          {models}
          placeholder="Model"
          disabled={streaming}
          ariaLabel={selectedModelName}
          onchange={onmodelchange}
        />
        {#if modelsError}
          <span class="dokk-chat-header__model-error" role="alert"
            >Models unavailable</span
          >
        {/if}
      {/if}
    </div>
    {#if onpermissionmodechange}
      <div class="dokk-chat-header__mode">
        <Select
          value={permissionMode}
          options={modeOptions}
          placeholder="Mode"
          disabled={streaming}
          ariaLabel="Permission mode"
          onchange={onpermissionmodechange}
        />
      </div>
    {/if}
    {#if ontogglefiles}
      <div class="dokk-chat-header__files">
        <IconButton
          icon="panelRight"
          label="Toggle files panel"
          size="sm"
          variant="ghost"
          pressed={filesOpen}
          onclick={ontogglefiles}
        />
      </div>
    {/if}
  </div>
</header>

<style>
  .dokk-chat-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dokk-spacing-md);
    min-height: var(--dokk-component-chatHeader-title-row-min-height);
    padding: var(--dokk-component-chatHeader-pad-top)
      var(--dokk-component-chatHeader-pad-end)
      var(--dokk-component-chatHeader-pad-bottom)
      var(--dokk-component-chatHeader-pad-start);
    border-bottom: var(--dokk-hairline-width) solid
      var(--dokk-semantic-surfaceContainerHigh);
  }

  .dokk-chat-header__title {
    margin: 0;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font: var(--dokk-style-headline);
    color: var(--dokk-semantic-onSurface);
  }

  .dokk-chat-header__controls,
  .dokk-chat-header__model,
  .dokk-chat-header__mode {
    display: flex;
    align-items: center;
    gap: var(--dokk-spacing-sm);
    flex-shrink: 0;
  }

  .dokk-chat-header__model-error {
    font: var(--dokk-style-caption);
    color: var(--dokk-color-danger-400);
  }

  .dokk-chat-header__model-hint {
    font: var(--dokk-style-caption);
    color: var(--dokk-semantic-onSurfaceMuted);
  }
</style>
