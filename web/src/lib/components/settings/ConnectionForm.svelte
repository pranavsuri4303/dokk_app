<script lang="ts">
  import Button from '../atoms/Button.svelte';
  import Input from '../atoms/Input.svelte';
  import Select from '../molecules/Select.svelte';
  import { connections } from '$stores/connections.svelte';
  import { PROVIDER_PRESETS, presetById } from '$lib/providers/catalog';

  const isEditing = $derived(connections.editingId !== null);
  const isOllama = $derived(presetById(connections.presetId)?.kind === 'ollama');
  const editingConnection = $derived(
    connections.editingId
      ? connections.connections.find(
          (item) => item.id === connections.editingId
        )
      : undefined
  );

  const presetOptions = PROVIDER_PRESETS.map((preset) => ({
    value: preset.id,
    label: preset.label
  }));

  function applyPreset(id: string) {
    const preset = presetById(id);
    if (!preset) return;
    connections.presetId = id;
    connections.url = preset.baseUrl;
    connections.prefix = preset.kind === 'ollama' ? '' : preset.id;
  }
</script>

<form
  class="providers-form"
  onsubmit={(event) => {
    event.preventDefault();
    void connections.saveForm();
  }}
>
  <div class="providers-form__field">
    {#if isEditing}
      <p class="providers-form__readonly">
        {presetById(connections.presetId)?.label ?? 'Custom'} —{' '}
        <span class="providers-form__muted">kind is fixed after creation</span>
      </p>
    {:else}
      <Select
        value={connections.presetId}
        options={presetOptions}
        placeholder="Provider"
        ariaLabel="Provider preset"
        onchange={applyPreset}
      />
    {/if}
  </div>

  <div class="providers-form__field">
    <Input
      bind:value={connections.label}
      label="Label"
      placeholder="My OpenAI"
      ariaLabel="Label"
    />
    <p class="providers-form__hint">Optional display name for this connection.</p>
  </div>

  <div class="providers-form__field">
    <Input
      bind:value={connections.url}
      label="Base URL"
      type="url"
      placeholder="https://api.example.com/v1"
      ariaLabel="Base URL"
    />
  </div>

  <div class="providers-form__field">
    <Input
      bind:value={connections.key}
      label={isEditing ? 'API key (leave blank to keep)' : 'API key'}
      type="password"
      placeholder={isEditing ? 'Leave blank to keep' : 'sk-…'}
      ariaLabel="API key"
      autocomplete="off"
    />
    <p class="providers-form__hint">
      {isEditing
        ? 'Blank keeps the current key; typing rotates it. Use “Clear key” to remove it.'
        : 'Stored encrypted per user and never shown again.'}
    </p>
  </div>

  {#if !isOllama}
    <div class="providers-form__field">
      <Input
        bind:value={connections.prefix}
        label="Model prefix"
        placeholder="openai"
        ariaLabel="Model prefix"
      />
      <p class="providers-form__hint">
        Namespace used when adding discovered models, e.g.{' '}
        <code class="providers-form__code">{connections.prefix || 'openai'}:gpt-4o</code>.
      </p>
    </div>
  {/if}

  {#if connections.formError}
    <div class="providers-form__error" role="alert">{connections.formError}</div>
  {/if}

  {#if isEditing && editingConnection?.has_key}
    <div class="providers-form__field">
      <Button
        variant="ghost"
        size="sm"
        onclick={() => {
          if (editingConnection)
            void connections.clearKey(editingConnection);
        }}
      >
        Clear API key
      </Button>
    </div>
  {/if}

  <div class="providers-form__actions">
    <Button
      variant="secondary"
      onclick={() => connections.closeForm()}
    >
      Cancel
    </Button>
    <Button
      type="submit"
      variant="primary"
      loading={connections.formState === 'saving'}
    >
      Save
    </Button>
  </div>
</form>

<style>
  .providers-form {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-md);
  }

  .providers-form__field {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-xs);
  }

  .providers-form__readonly {
    margin: 0;
    font: var(--dokk-style-bodyStrong);
    color: var(--dokk-semantic-onSurface);
  }

  .providers-form__muted {
    color: var(--dokk-semantic-onSurfaceMuted);
    font: var(--dokk-style-caption);
  }

  .providers-form__hint {
    margin: 0;
    font: var(--dokk-style-caption);
    color: var(--dokk-semantic-onSurfaceMuted);
  }

  .providers-form__code {
    font: var(--dokk-style-code);
    color: var(--dokk-semantic-onSurfaceSecondary);
  }

  .providers-form__error {
    padding: var(--dokk-spacing-sm) var(--dokk-spacing-md);
    border-radius: var(--dokk-radius-md);
    border-left: var(--dokk-borderWidth-thick) solid var(--dokk-color-danger-400);
    background: var(--dokk-semantic-surfaceContainerHigh);
    color: var(--dokk-semantic-onSurface);
    font: var(--dokk-style-body);
  }

  .providers-form__actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--dokk-spacing-sm);
  }
</style>
