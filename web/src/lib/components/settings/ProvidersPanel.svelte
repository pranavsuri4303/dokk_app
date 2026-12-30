<script lang="ts">
  import { Dialog } from 'bits-ui';
  import Badge from '../atoms/Badge.svelte';
  import Button from '../atoms/Button.svelte';
  import Icon from '../atoms/Icon.svelte';
  import IconButton from '../atoms/IconButton.svelte';
  import Spinner from '../atoms/Spinner.svelte';
  import EmptyState from '../molecules/EmptyState.svelte';
  import ConnectionForm from './ConnectionForm.svelte';
  import ModelPickerList from './ModelPickerList.svelte';
  import { connections } from '$stores/connections.svelte';
  import type { ConnectionResponse } from '$lib/api/types';

  let confirmingId = $state<string | null>(null);

  const discoveryConnection = $derived(
    connections.discovery
      ? connections.connections.find(
          (item) => item.id === connections.discovery?.connectionId
        )
      : undefined
  );

  function connectionLabel(connection: ConnectionResponse): string {
    const name = connection.config?.name;
    return typeof name === 'string' && name.trim()
      ? name.trim()
      : connection.url;
  }

  function kindTone(
    kind: ConnectionResponse['kind']
  ): 'default' | 'info' | 'warning' | 'danger' {
    if (kind === 'ollama') return 'info';
    if (kind === 'mcp') return 'warning';
    if (kind === 'acp') return 'danger';
    return 'default';
  }
</script>

<Dialog.Root
  bind:open={connections.open}
  onOpenChange={(open) => {
    if (!open) connections.closePanel();
  }}
>
  <Dialog.Portal>
    <Dialog.Overlay class="providers__overlay" />
    <Dialog.Content class="providers__content">
      <header class="providers__header">
        <div class="providers__heading">
          <Dialog.Title class="providers__title">Providers</Dialog.Title>
          <Dialog.Description class="providers__description">
            Connect model providers and add their models to Dokk.
          </Dialog.Description>
        </div>
        <Dialog.Close>
          {#snippet child({ props })}
            <IconButton
              icon="x"
              label="Close providers"
              variant="ghost"
              size="sm"
              {...props}
            />
          {/snippet}
        </Dialog.Close>
      </header>

      <div class="providers__body">
        {#if connections.formOpen}
          <ConnectionForm />
        {:else if discoveryConnection}
          <ModelPickerList connection={discoveryConnection} />
        {:else}
          <div class="providers__list">
            {#if connections.state === 'loading' && connections.connections.length === 0}
              <div class="providers__state" role="status">
                <Spinner size="sm" />
                <span>Loading providers…</span>
              </div>
            {:else if connections.state === 'error' && connections.connections.length === 0}
              <div class="providers__state" role="alert">
                <Icon name="alert" size="md" tone="danger" />
                <p class="providers__error">
                  {connections.error ?? 'Could not load providers.'}
                </p>
                <Button
                  variant="secondary"
                  onclick={() => void connections.load()}
                >
                  Retry
                </Button>
              </div>
            {:else if connections.connections.length === 0}
              <EmptyState
                icon="wifi"
                title="No providers yet"
                description="Add an OpenAI-compatible provider or a local Ollama server, then fetch and add its models."
              />
            {:else}
              <ul class="providers__items" aria-label="Provider connections">
                {#each connections.connections as connection (connection.id)}
                  <li class="providers__item">
                    <div class="providers__item-main">
                      <div class="providers__item-heading">
                        <span class="providers__item-name">
                          {connectionLabel(connection)}
                        </span>
                        <Badge variant={kindTone(connection.kind)}>
                          {connection.kind}
                        </Badge>
                        {#if typeof connection.config?.prefix === 'string' && connection.config.prefix}
                          <span class="providers__item-prefix">
                            {connection.config.prefix}:
                          </span>
                        {/if}
                      </div>
                      <span class="providers__item-url">{connection.url}</span>
                      <span class="providers__item-key">
                        {#if connection.has_key}
                          <Icon name="lock" size="sm" tone="muted" />
                          <span>{connection.key_hint ?? 'Key stored'}</span>
                        {:else}
                          <Icon name="wifiOff" size="sm" tone="muted" />
                          <span>No API key</span>
                        {/if}
                      </span>
                    </div>
                    <div class="providers__item-actions">
                      <Button
                        variant="ghost"
                        size="xs"
                        loading={connections.discoveringId === connection.id}
                        onclick={() => void connections.fetchModels(connection)}
                      >
                        Fetch models
                      </Button>
                      <IconButton
                        icon="pencil"
                        label="Edit {connectionLabel(connection)}"
                        variant="ghost"
                        size="sm"
                        onclick={() => connections.openEdit(connection)}
                      />
                      <IconButton
                        icon="trash"
                        label="Delete {connectionLabel(connection)}"
                        variant="ghost"
                        size="sm"
                        onclick={() => (confirmingId = connection.id)}
                      />
                    </div>
                    {#if confirmingId === connection.id}
                      <div class="providers__confirm" role="alertdialog">
                        <span>Delete this connection?</span>
                        <Button
                          variant="ghost"
                          size="xs"
                          onclick={() => (confirmingId = null)}
                        >
                          Cancel
                        </Button>
                        <Button
                          variant="destructive"
                          size="xs"
                          loading={connections.deletingId === connection.id}
                          onclick={() => {
                            confirmingId = null;
                            void connections.remove(connection);
                          }}
                        >
                          Delete
                        </Button>
                      </div>
                    {/if}
                  </li>
                {/each}
              </ul>
            {/if}

            {#if connections.error && connections.connections.length > 0}
              <div class="providers__error-banner" role="alert">
                {connections.error}
              </div>
            {/if}

            <div class="providers__add">
              <Button
                variant="secondary"
                onclick={() => connections.openCreate('openai')}
              >
                <Icon name="plus" size="sm" />
                Add connection
              </Button>
            </div>

            <p class="providers__note">
              <Icon name="lock" size="sm" tone="muted" />
              <span>
                API keys are stored encrypted per user and never shown again.
                Only a masked hint is displayed.
              </span>
            </p>
          </div>
        {/if}
      </div>
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>

<style>
  :global(.providers__overlay) {
    position: fixed;
    inset: 0;
    z-index: var(--dokk-zIndex-overlay);
    background: color-mix(
      in srgb,
      var(--dokk-semantic-surfaceDim) 72%,
      transparent
    );
  }

  :global(.providers__content) {
    position: fixed;
    top: 50%;
    left: 50%;
    z-index: var(--dokk-zIndex-modal);
    width: min(640px, calc(100vw - 32px));
    max-height: min(80vh, 720px);
    transform: translate(-50%, -50%);
    display: flex;
    flex-direction: column;
    border-radius: var(--dokk-radius-lg);
    border: var(--dokk-borderWidth-thin) solid
      var(--dokk-semantic-surfaceContainerHigh);
    background: var(--dokk-semantic-surfaceRaised);
    color: var(--dokk-semantic-onSurface);
    box-shadow: var(--dokk-elevation-shadow-level3);
  }

  .providers__header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--dokk-spacing-md);
    padding: var(--dokk-spacing-lg) var(--dokk-spacing-lg) var(--dokk-spacing-sm);
  }

  .providers__heading {
    min-width: 0;
  }

  :global(.providers__title) {
    margin: 0;
    font: var(--dokk-style-title);
    color: var(--dokk-semantic-onSurface);
  }

  :global(.providers__description) {
    margin: var(--dokk-spacing-xs) 0 0;
    color: var(--dokk-semantic-onSurfaceSecondary);
    font: var(--dokk-style-body);
  }

  .providers__body {
    overflow-y: auto;
    padding: 0 var(--dokk-spacing-lg) var(--dokk-spacing-lg);
  }

  .providers__list {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-md);
  }

  .providers__state {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--dokk-spacing-sm);
    padding: var(--dokk-spacing-xl) var(--dokk-spacing-md);
    color: var(--dokk-semantic-onSurfaceSecondary);
    font: var(--dokk-style-body);
  }

  .providers__state:has(.providers__error) {
    flex-direction: column;
  }

  .providers__error {
    margin: 0;
    color: var(--dokk-semantic-onSurface);
    text-align: center;
  }

  .providers__items {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-sm);
  }

  .providers__item {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-sm);
    padding: var(--dokk-spacing-md);
    border-radius: var(--dokk-radius-md);
    border: var(--dokk-borderWidth-thin) solid
      var(--dokk-semantic-surfaceContainerHigh);
    background: var(--dokk-semantic-surface);
  }

  .providers__item-main {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-xs);
    min-width: 0;
  }

  .providers__item-heading {
    display: flex;
    align-items: center;
    gap: var(--dokk-spacing-sm);
    min-width: 0;
  }

  .providers__item-name {
    font: var(--dokk-style-bodyStrong);
    color: var(--dokk-semantic-onSurface);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .providers__item-prefix {
    font: var(--dokk-style-code);
    color: var(--dokk-semantic-onSurfaceMuted);
  }

  .providers__item-url {
    font: var(--dokk-style-caption);
    color: var(--dokk-semantic-onSurfaceMuted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .providers__item-key {
    display: inline-flex;
    align-items: center;
    gap: var(--dokk-spacing-xs);
    font: var(--dokk-style-caption);
    color: var(--dokk-semantic-onSurfaceSecondary);
  }

  .providers__item-actions {
    display: flex;
    align-items: center;
    gap: var(--dokk-spacing-xs);
  }

  .providers__confirm {
    display: flex;
    align-items: center;
    gap: var(--dokk-spacing-sm);
    padding: var(--dokk-spacing-sm) var(--dokk-spacing-md);
    border-radius: var(--dokk-radius-md);
    background: var(--dokk-semantic-surfaceContainerHigh);
    font: var(--dokk-style-body);
  }

  .providers__confirm span {
    flex: 1;
    min-width: 0;
  }

  .providers__error-banner {
    padding: var(--dokk-spacing-sm) var(--dokk-spacing-md);
    border-radius: var(--dokk-radius-md);
    border-left: var(--dokk-borderWidth-thick) solid var(--dokk-color-danger-400);
    background: var(--dokk-semantic-surfaceContainerHigh);
    color: var(--dokk-semantic-onSurface);
    font: var(--dokk-style-body);
  }

  .providers__add {
    display: flex;
    justify-content: flex-start;
  }

  .providers__note {
    display: flex;
    align-items: flex-start;
    gap: var(--dokk-spacing-sm);
    margin: 0;
    padding-top: var(--dokk-spacing-sm);
    border-top: var(--dokk-borderWidth-thin) solid
      var(--dokk-semantic-surfaceContainerHigh);
    color: var(--dokk-semantic-onSurfaceMuted);
    font: var(--dokk-style-caption);
  }
</style>
