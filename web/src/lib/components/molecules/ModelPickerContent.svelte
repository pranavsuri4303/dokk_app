<script lang="ts">
    import Icon from "../atoms/Icon.svelte";
    import IconButton from "../atoms/IconButton.svelte";
    import ModelPickerListRow from "./ModelPickerListRow.svelte";
    import ModelPickerSidebar from "./ModelPickerSidebar.svelte";
    import type { ModelSummary } from "$lib/api/types";
    import {
        listProviders,
        modelsForProvider,
        providerKeyFromId,
        toSearchableModel,
    } from "$lib/model-picker/group";
    import { rankModelPickerSearch } from "$lib/model-picker/search";

    let {
        value = "",
        models = [],
        onselect,
        onclose,
    }: {
        value?: string;
        models?: ModelSummary[];
        onselect?: (id: string) => void;
        onclose?: () => void;
    } = $props();

    let search = $state("");
    let highlightIndex = $state(0);
    let highlightTouched = $state(false);
    let providerOverride = $state<string | null>(null);
    let searchEl = $state<HTMLInputElement | null>(null);
    let listEl = $state<HTMLDivElement | null>(null);
    let panelEl = $state<HTMLDivElement | null>(null);

    function attachSearch(node: HTMLInputElement) {
        searchEl = node;
        return () => {
            if (searchEl === node) searchEl = null;
        };
    }

    function attachList(node: HTMLDivElement) {
        listEl = node;
        return () => {
            if (listEl === node) listEl = null;
        };
    }

    function attachPanel(node: HTMLDivElement) {
        panelEl = node;
        return () => {
            if (panelEl === node) panelEl = null;
        };
    }

    const providers = $derived(listProviders(models));
    const isSearching = $derived(search.trim().length > 0);
    const showSidebar = $derived(!isSearching && providers.length > 1);
    const selectedProvider = $derived.by(() => {
        if (
            providerOverride !== null &&
            providers.some((provider) => provider.key === providerOverride)
        ) {
            return providerOverride;
        }
        const fromValue = providerKeyFromId(value);
        if (providers.some((provider) => provider.key === fromValue))
            return fromValue;
        return providers[0]?.key ?? "";
    });

    const visibleModels = $derived.by(() => {
        if (isSearching) {
            return rankModelPickerSearch(models, search, toSearchableModel);
        }
        return modelsForProvider(models, selectedProvider);
    });

    const selectedIndex = $derived(
        visibleModels.findIndex((model) => model.id === value),
    );

    const clampedHighlight = $derived.by(() => {
        if (visibleModels.length === 0) return -1;
        if (!highlightTouched && selectedIndex >= 0) return selectedIndex;
        return Math.min(Math.max(highlightIndex, 0), visibleModels.length - 1);
    });

    const emptyLabel = $derived(
        models.length === 0
            ? "No models"
            : isSearching
              ? "No models match your search."
              : "No models",
    );

    export function focusSearch() {
        searchEl?.focus({ preventScroll: true });
    }

    function selectProvider(key: string) {
        providerOverride = key;
        highlightIndex = 0;
        highlightTouched = false;
        queueMicrotask(() => focusSearch());
    }

    function moveHighlight(delta: number) {
        if (visibleModels.length === 0) return;
        const next =
            (clampedHighlight + delta + visibleModels.length) %
            visibleModels.length;
        highlightTouched = true;
        highlightIndex = next;
        queueMicrotask(() => {
            const id = visibleModels[next]?.id;
            if (!id || !listEl) return;
            listEl
                .querySelector(
                    `#${CSS.escape(`dokk-model-picker-option-${id}`)}`,
                )
                ?.scrollIntoView({ block: "nearest" });
        });
    }

    function chooseHighlighted() {
        const model = visibleModels[clampedHighlight];
        if (model) onselect?.(model.id);
    }

    function handleSearchKeydown(event: KeyboardEvent) {
        if (event.isComposing || event.keyCode === 229) return;
        if (event.key === "Escape") {
            event.preventDefault();
            event.stopPropagation();
            onclose?.();
            return;
        }
        if (event.key === "ArrowDown") {
            event.preventDefault();
            moveHighlight(1);
            return;
        }
        if (event.key === "ArrowUp") {
            event.preventDefault();
            moveHighlight(-1);
            return;
        }
        if (event.key === "Enter") {
            event.preventDefault();
            chooseHighlighted();
            return;
        }
        if (
            showSidebar &&
            event.key === "ArrowLeft" &&
            !event.shiftKey &&
            search.length === 0
        ) {
            event.preventDefault();
            panelEl
                ?.querySelector<HTMLButtonElement>(
                    '[data-model-picker-sidebar] button[aria-pressed="true"]',
                )
                ?.focus();
        }
    }

    function handleSearchInput(event: Event) {
        search = (event.currentTarget as HTMLInputElement).value;
        highlightIndex = 0;
        highlightTouched = true;
    }
</script>

<div
    class="dokk-model-picker__panel"
    data-model-picker-content="true"
    {@attach attachPanel}
>
    {#if showSidebar}
        <ModelPickerSidebar
            {providers}
            selectedKey={selectedProvider}
            onselect={selectProvider}
            onfocussearch={focusSearch}
        />
    {/if}
    <div class="dokk-model-picker__main">
        <div class="dokk-model-picker__search">
            <Icon name="search" size="compact" tone="muted" />
            <input
                {@attach attachSearch}
                class="dokk-model-picker__search-input"
                type="text"
                placeholder="Search models"
                aria-label="Filter models"
                aria-controls="dokk-model-picker-results"
                aria-autocomplete="list"
                autocomplete="off"
                value={search}
                oninput={handleSearchInput}
                onkeydown={handleSearchKeydown}
            />
            {#if search.length > 0}
                <IconButton
                    icon="x"
                    label="Clear search"
                    size="xs"
                    variant="ghost"
                    onclick={() => {
                        search = "";
                        highlightIndex = 0;
                        highlightTouched = false;
                        focusSearch();
                    }}
                />
            {/if}
        </div>
        <div
            class="dokk-model-picker__list"
            id="dokk-model-picker-results"
            role="listbox"
            aria-label="Models"
            {@attach attachList}
        >
            {#if visibleModels.length === 0}
                <p class="dokk-model-picker__empty" role="status">
                    {emptyLabel}
                </p>
            {:else}
                {#each visibleModels as model, index (model.id)}
                    <ModelPickerListRow
                        {model}
                        selected={model.id === value}
                        highlighted={index === clampedHighlight}
                        showProvider={isSearching}
                        onselect={(id) => onselect?.(id)}
                        onhighlight={() => {
                            highlightTouched = true;
                            highlightIndex = index;
                        }}
                    />
                {/each}
            {/if}
        </div>
    </div>
</div>

<style>
    .dokk-model-picker__panel {
        display: flex;
        flex-direction: row;
        width: min(
            var(--dokk-component-menu-max-width),
            calc(100vw - var(--dokk-spacing-xxl))
        );
        height: var(--dokk-component-modelPicker-max-height);
        overflow: hidden;
    }

    .dokk-model-picker__main {
        display: flex;
        flex: 1;
        flex-direction: column;
        min-width: 0;
        min-height: 0;
    }

    .dokk-model-picker__search {
        display: flex;
        align-items: center;
        gap: var(--dokk-spacing-xs);
        flex-shrink: 0;
        padding: 0 var(--dokk-spacing-sm);
        border-bottom: var(--dokk-borderWidth-hairline) solid
            var(--dokk-semantic-surfaceContainerHigh);
    }

    .dokk-model-picker__search-input {
        flex: 1;
        min-width: 0;
        height: var(--dokk-spacing-xxl);
        border: none;
        background: transparent;
        color: var(--dokk-semantic-onSurface);
        font: var(--dokk-style-subhead);
        outline: none;
    }

    .dokk-model-picker__search-input::placeholder {
        color: var(--dokk-semantic-onSurfaceMuted);
    }

    .dokk-model-picker__list {
        display: flex;
        flex: 1;
        flex-direction: column;
        gap: var(--dokk-spacing-xxxs);
        min-height: 0;
        overflow-y: auto;
        padding: var(--dokk-spacing-xs);
    }

    .dokk-model-picker__empty {
        margin: 0;
        padding: var(--dokk-spacing-md) var(--dokk-spacing-sm);
        font: var(--dokk-style-subhead);
        color: var(--dokk-semantic-onSurfaceSecondary);
        text-align: center;
    }
</style>
