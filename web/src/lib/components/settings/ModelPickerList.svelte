<script lang="ts">
  import Button from '../atoms/Button.svelte';
  import Icon from '../atoms/Icon.svelte';
  import IconButton from '../atoms/IconButton.svelte';
  import Input from '../atoms/Input.svelte';
  import Spinner from '../atoms/Spinner.svelte';
  import EmptyState from '../molecules/EmptyState.svelte';
  import { connections } from '$stores/connections.svelte';
  import type { ConnectionResponse } from '$lib/api/types';

  let { connection }: { connection: ConnectionResponse } = $props();

  const isOllama = $derived(connection.kind === 'ollama');
  const models = $derived(connections.discovery?.models ?? []);
  const discoveryState = $derived(
    connections.discovery?.state ?? 'loading'
  );
  const truncated = $derived(connections.discovery?.truncated === true);
</script>

<div class="providers-models">
  <div class="providers-models__header">
    <IconButton
      icon="arrowLeft"
      label="Back to providers"
      variant="ghost"
      size="sm"
      onclick={() => connections.closeDiscovery()}
    />
    <div class="providers-models__heading">
      <strong class="providers-models__title">Add models</strong>
      <span class="providers-models__subtitle">{connection.url}</span>
    </div>
  </div>

  {#if !isOllama}
    <div class="providers-models__prefix">
      <Input
        bind:value={connections.discoveryPrefix}
        label="Model prefix"
        placeholder="openai"
        ariaLabel="Model prefix"
      />
      <p class="providers-models__hint">
        Models are registered as{' '}
        <code class="providers-models__code">{connections.discoveryPrefix || 'openai'}:&lt;id&gt;</code>.
      </p>
    </div>
  {/if}

  {#if discoveryState === 'loading'}
    <div class="providers-models__state" role="status">
      <Spinner size="sm" />
      <span>Fetching models…</span>
    </div>
  {:else if discoveryState === 'error'}
    <div class="providers-models__state" role="alert">
      <Icon name="alert" size="md" tone="danger" />
      <p class="providers-models__error">
        {connections.discovery?.error ?? 'Could not fetch models.'}
      </p>
      <Button variant="secondary" onclick={() => void connections.fetchModels(connection)}>
        Retry
      </Button>
    </div>
  {:else if models.length === 0}
    <EmptyState
      icon="database"
      title="No models found"
      description="This endpoint returned no models."
    />
  {:else}
    <div class="providers-models__toolbar">
      <span class="providers-models__count">
        {connections.selected.length} of {models.length} selected
      </span>
      <div class="providers-models__toolbar-actions">
        <Button variant="ghost" size="xs" onclick={() => connections.selectAll()}>
          Select all
        </Button>
        <Button
          variant="ghost"
          size="xs"
          onclick={() => connections.clearSelection()}
        >
          Clear
        </Button>
      </div>
    </div>
    {#if truncated}
      <p class="providers-models__hint">
        Showing a capped subset of the endpoint's models.
      </p>
    {/if}
    <ul class="providers-models__list" aria-label="Discovered models">
      {#each models as model (model.id)}
        <li class="providers-models__row">
          <label class="providers-models__label">
            <input
              type="checkbox"
              class="providers-models__checkbox"
              checked={connections.selected.includes(model.id)}
              onchange={() => connections.toggleSelected(model.id)}
            />
            <span class="providers-models__names">
              <span class="providers-models__name">
                {model.name?.trim() ? model.name : model.id}
              </span>
              <code class="providers-models__id">
                {connections.modelIdFor(connection, model.id)}
              </code>
            </span>
          </label>
        </li>
      {/each}
    </ul>
  {/if}

  {#if connections.addError}
    <div class="providers-models__error" role="alert">
      {connections.addError}
    </div>
  {/if}

  {#if discoveryState === 'ready' && models.length > 0}
    <div class="providers-models__actions">
      <Button
        variant="primary"
        disabled={connections.selected.length === 0}
        loading={connections.adding}
        onclick={() => void connections.addSelectedModels(connection)}
      >
        {connections.selected.length > 0
          ? `Add ${connections.selected.length} selected model${connections.selected.length === 1 ? '' : 's'}`
          : 'Add selected models'}
      </Button>
    </div>
  {/if}
</div>

<style>
  .providers-models {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-md);
  }

  .providers-models__header {
    display: flex;
    align-items: center;
    gap: var(--dokk-spacing-sm);
  }

  .providers-models__heading {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .providers-models__title {
    font: var(--dokk-style-bodyStrong);
    color: var(--dokk-semantic-onSurface);
  }

  .providers-models__subtitle {
    font: var(--dokk-style-caption);
    color: var(--dokk-semantic-onSurfaceMuted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .providers-models__prefix {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-xs);
  }

  .providers-models__hint {
    margin: 0;
    font: var(--dokk-style-caption);
    color: var(--dokk-semantic-onSurfaceMuted);
  }

  .providers-models__code {
    font: var(--dokk-style-code);
    color: var(--dokk-semantic-onSurfaceSecondary);
  }

  .providers-models__state {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--dokk-spacing-sm);
    padding: var(--dokk-spacing-xl) var(--dokk-spacing-md);
    color: var(--dokk-semantic-onSurfaceSecondary);
    font: var(--dokk-style-body);
  }

  .providers-models__state:has(.providers-models__error) {
    flex-direction: column;
  }

  .providers-models__error {
    margin: 0;
    color: var(--dokk-semantic-onSurface);
    font: var(--dokk-style-body);
    text-align: center;
  }

  .providers-models__toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dokk-spacing-sm);
  }

  .providers-models__count {
    font: var(--dokk-style-caption);
    color: var(--dokk-semantic-onSurfaceMuted);
  }

  .providers-models__toolbar-actions {
    display: flex;
    gap: var(--dokk-spacing-xs);
  }

  .providers-models__list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
    max-height: 320px;
    overflow-y: auto;
  }

  .providers-models__row {
    margin: 0;
  }

  .providers-models__label {
    display: flex;
    align-items: center;
    gap: var(--dokk-spacing-sm);
    padding: var(--dokk-spacing-sm) var(--dokk-spacing-md);
    border-radius: var(--dokk-radius-md);
    cursor: pointer;
  }

  .providers-models__label:hover {
    background: var(--dokk-semantic-surfaceContainerHigh);
  }

  .providers-models__checkbox {
    width: var(--dokk-iconSize-md);
    height: var(--dokk-iconSize-md);
    flex-shrink: 0;
    accent-color: var(--dokk-semantic-accent);
    cursor: pointer;
  }

  .providers-models__names {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .providers-models__name {
    color: var(--dokk-semantic-onSurface);
    font: var(--dokk-style-body);
  }

  .providers-models__id {
    font: var(--dokk-style-code);
    color: var(--dokk-semantic-onSurfaceMuted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .providers-models__actions {
    display: flex;
    justify-content: flex-end;
  }
</style>
