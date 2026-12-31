<script lang="ts">
  import { Combobox } from 'bits-ui';
  import Icon from '../atoms/Icon.svelte';
  import IconButton from '../atoms/IconButton.svelte';
  import type { ModelSummary } from '$lib/api/types';

  type ModelGroup = {
    key: string;
    heading: string | null;
    models: ModelSummary[];
  };

  let {
    value = '',
    models = [],
    placeholder = 'Model',
    disabled = false,
    ariaLabel = 'Model',
    onchange
  }: {
    value?: string;
    models?: ModelSummary[];
    placeholder?: string;
    disabled?: boolean;
    ariaLabel?: string;
    onchange?: (id: string) => void;
  } = $props();

  let open = $state(false);
  let search = $state('');

  const currentLabel = $derived(
    models.find((model) => model.id === value)?.name ||
      models.find((model) => model.id === value)?.id ||
      placeholder
  );

  const query = $derived(search.trim().toLowerCase());

  const filteredModels = $derived(
    query.length === 0
      ? models
      : models.filter((model) => {
          const name = (model.name || '').toLowerCase();
          const id = model.id.toLowerCase();
          return name.includes(query) || id.includes(query);
        })
  );

  const comboboxItems = $derived(
    filteredModels.map((model) => ({
      value: model.id,
      label: `${model.name || model.id} ${model.id}`
    }))
  );

  const groupedModels = $derived(groupModels(filteredModels));

  const searchResultId = 'dokk-model-picker-results';

  function groupModels(list: ModelSummary[]): ModelGroup[] {
    const buckets: Record<string, ModelSummary[]> = {};

    for (const model of list) {
      const colon = model.id.indexOf(':');
      const key = colon > 0 ? model.id.slice(0, colon) : '';
      buckets[key] ??= [];
      buckets[key].push(model);
    }

    const order = Object.keys(buckets).sort((a, b) => {
      if (a === '') return 1;
      if (b === '') return -1;
      return a.localeCompare(b);
    });

    return order.map((key) => ({
      key,
      heading: key.length > 0 ? key : null,
      models: buckets[key] ?? []
    }));
  }

  function clearSearch() {
    search = '';
  }

  function handleOpenChange(next: boolean) {
    open = next;
    if (!next) {
      search = '';
    }
  }
</script>

<Combobox.Root
  type="single"
  {value}
  bind:open
  inputValue={search}
  items={comboboxItems}
  allowDeselect={false}
  {disabled}
  loop
  onOpenChange={handleOpenChange}
  onValueChange={(next) => {
    if (next) onchange?.(next);
  }}
>
  <Combobox.Trigger class="dokk-model-picker__trigger" aria-label={ariaLabel}>
    <span class="dokk-model-picker__value">{currentLabel}</span>
    <Icon name="chevronDown" size="sm" />
  </Combobox.Trigger>
  <Combobox.Portal>
    <Combobox.Content class="dokk-model-picker__content" sideOffset={4}>
      <div class="dokk-model-picker__search">
        <Icon name="search" size="sm" />
        <Combobox.Input
          class="dokk-model-picker__search-input"
          placeholder="Search models"
          aria-label="Filter models"
          aria-controls={searchResultId}
          oninput={(e) => {
            search = (e.currentTarget as HTMLInputElement).value;
          }}
        />
        {#if search.length > 0}
          <IconButton
            icon="x"
            label="Clear search"
            size="xs"
            variant="ghost"
            onclick={clearSearch}
          />
        {/if}
      </div>
      <Combobox.Viewport class="dokk-model-picker__viewport" id={searchResultId}>
        {#if filteredModels.length === 0}
          <p class="dokk-model-picker__empty" role="status">No models match your search.</p>
        {:else}
          {#each groupedModels as group (group.key)}
            <Combobox.Group>
              {#if group.heading}
                <Combobox.GroupHeading class="dokk-model-picker__group-heading">
                  {group.heading}
                </Combobox.GroupHeading>
              {/if}
              {#each group.models as model (model.id)}
                <Combobox.Item
                  value={model.id}
                  label={`${model.name || model.id} ${model.id}`}
                >
                  {#snippet child({ props, selected, highlighted })}
                    <div
                      {...props}
                      class="dokk-model-picker__item"
                      aria-selected={selected ? 'true' : 'false'}
                      aria-current={highlighted ? 'true' : undefined}
                    >
                      <span class="dokk-model-picker__item-label">
                        <span class="dokk-model-picker__name">{model.name || model.id}</span>
                        {#if model.name && model.name !== model.id}
                          <span class="dokk-model-picker__id">{model.id}</span>
                        {/if}
                      </span>
                      {#if selected}
                        <Icon name="check" size="sm" />
                      {/if}
                    </div>
                  {/snippet}
                </Combobox.Item>
              {/each}
            </Combobox.Group>
          {/each}
        {/if}
      </Combobox.Viewport>
    </Combobox.Content>
  </Combobox.Portal>
</Combobox.Root>

<style>
  :global(.dokk-model-picker__trigger) {
    display: inline-flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dokk-spacing-sm);
    min-width: 0;
    max-width: min(240px, 42vw);
    height: var(--dokk-controlSize-sm-height);
    padding: 0 var(--dokk-controlSize-sm-padding-x);
    border-radius: var(--dokk-radius-lg);
    border: var(--dokk-borderWidth-thin) solid var(--dokk-semantic-outlineVariant);
    background: var(--dokk-semantic-surfaceContainer);
    color: var(--dokk-semantic-onSurface);
    font: var(--dokk-style-caption);
    cursor: pointer;
  }

  :global(.dokk-model-picker__trigger:focus-visible) {
    outline: var(--dokk-borderWidth-thick) solid var(--dokk-semantic-focusRing);
    outline-offset: 2px;
  }

  :global(.dokk-model-picker__trigger[data-disabled]) {
    opacity: 0.6;
    cursor: not-allowed;
  }

  .dokk-model-picker__value {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  :global(.dokk-model-picker__content) {
    z-index: var(--dokk-zIndex-dropdown);
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-xs);
    width: min(360px, 90vw);
    padding: var(--dokk-spacing-sm);
    border-radius: var(--dokk-radius-lg);
    border: var(--dokk-borderWidth-thin) solid var(--dokk-semantic-outlineVariant);
    background: var(--dokk-comp-menu-bg);
    color: var(--dokk-comp-menu-fg);
    box-shadow: var(--dokk-elevation-shadow-level2);
  }

  .dokk-model-picker__search {
    display: flex;
    align-items: center;
    gap: var(--dokk-spacing-xs);
    padding: 0 var(--dokk-spacing-xs);
    border-radius: var(--dokk-radius-lg);
    border: var(--dokk-borderWidth-thin) solid var(--dokk-semantic-outlineVariant);
    background: var(--dokk-semantic-surfaceContainerLow);
  }

  .dokk-model-picker__search :global(.dokk-icon) {
    flex-shrink: 0;
    color: var(--dokk-semantic-onSurfaceMuted);
  }

  :global(.dokk-model-picker__search-input) {
    flex: 1;
    min-width: 0;
    height: var(--dokk-component-modelPicker-row-height);
    border: none;
    background: transparent;
    color: var(--dokk-semantic-onSurface);
    font: var(--dokk-style-caption);
    outline: none;
  }

  :global(.dokk-model-picker__search-input::placeholder) {
    color: var(--dokk-semantic-onSurfaceMuted);
  }

  :global(.dokk-model-picker__viewport) {
    max-height: var(--dokk-component-modelPicker-max-height);
    overflow-y: auto;
    padding: var(--dokk-spacing-xs);
  }

  :global(.dokk-model-picker__group-heading) {
    padding: var(--dokk-spacing-xs) var(--dokk-spacing-sm);
    font: var(--dokk-style-caption);
    color: var(--dokk-semantic-onSurfaceMuted);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  :global(.dokk-model-picker__item) {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dokk-spacing-sm);
    min-height: var(--dokk-component-modelPicker-row-height);
    padding: 0 var(--dokk-spacing-sm);
    border-radius: var(--dokk-radius-lg);
    color: var(--dokk-semantic-onSurface);
    font: var(--dokk-style-caption);
    cursor: pointer;
  }

  :global(.dokk-model-picker__item[data-highlighted]) {
    background: var(--dokk-semantic-surfaceContainerHigh);
  }

  :global(.dokk-model-picker__item[data-selected]) {
    background: var(--dokk-semantic-surfaceContainerHighest);
    color: var(--dokk-semantic-onSurface);
  }

  :global(.dokk-model-picker__item[data-highlighted][data-selected]) {
    outline: var(--dokk-borderWidth-thin) solid var(--dokk-semantic-focusRing);
    outline-offset: -1px;
  }

  .dokk-model-picker__item-label {
    display: flex;
    flex-direction: column;
    min-width: 0;
    gap: 2px;
  }

  .dokk-model-picker__name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .dokk-model-picker__id {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font: var(--dokk-style-caption);
    color: var(--dokk-semantic-onSurfaceMuted);
  }

  .dokk-model-picker__empty {
    margin: 0;
    padding: var(--dokk-spacing-md) var(--dokk-spacing-sm);
    font: var(--dokk-style-caption);
    color: var(--dokk-semantic-onSurfaceSecondary);
    text-align: center;
  }
</style>