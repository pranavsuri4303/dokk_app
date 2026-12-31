<script lang="ts">
    import { Popover } from "bits-ui";
    import Icon from "../atoms/Icon.svelte";
    import ModelPickerContent from "./ModelPickerContent.svelte";
    import type { ModelSummary } from "$lib/api/types";
    import { modelDisplayName } from "$lib/model-picker/group";

    let {
        value = "",
        models = [],
        placeholder = "Model",
        disabled = false,
        ariaLabel = "Model",
        onchange,
    }: {
        value?: string;
        models?: ModelSummary[];
        placeholder?: string;
        disabled?: boolean;
        ariaLabel?: string;
        onchange?: (id: string) => void;
    } = $props();

    let open = $state(false);
    let content = $state<{ focusSearch: () => void } | null>(null);

    const currentLabel = $derived.by(() => {
        const match = models.find((model) => model.id === value);
        return match ? modelDisplayName(match) : placeholder;
    });

    function handleOpenChange(next: boolean) {
        if (disabled) {
            open = false;
            return;
        }
        open = next;
    }

    function handleSelect(id: string) {
        onchange?.(id);
        open = false;
    }
</script>

<Popover.Root {open} onOpenChange={handleOpenChange}>
    <Popover.Trigger
        class="dokk-model-picker__trigger"
        aria-label={ariaLabel}
        {disabled}
    >
        <span class="dokk-model-picker__value">{currentLabel}</span>
        <Icon name="chevronDown" size="compact" tone="muted" />
    </Popover.Trigger>
    <Popover.Portal>
        <Popover.Content
            class="dokk-model-picker__content"
            sideOffset={4}
            align="start"
            trapFocus={true}
            onOpenAutoFocus={(event) => {
                event.preventDefault();
                content?.focusSearch();
            }}
        >
            <ModelPickerContent
                bind:this={content}
                {value}
                {models}
                onselect={handleSelect}
                onclose={() => (open = false)}
            />
        </Popover.Content>
    </Popover.Portal>
</Popover.Root>

<style>
    :global(.dokk-model-picker__trigger) {
        display: inline-flex;
        align-items: center;
        justify-content: space-between;
        gap: var(--dokk-spacing-sm);
        min-width: 0;
        max-width: calc(var(--dokk-spacing-nav) * 6);
        height: var(--dokk-controlSize-sm-height);
        padding: 0 var(--dokk-controlSize-sm-padding-x);
        border-radius: var(--dokk-radius-lg);
        border: var(--dokk-borderWidth-hairline) solid
            var(--dokk-comp-dialog-border);
        background: var(--dokk-semantic-surfaceContainer);
        color: var(--dokk-semantic-onSurface);
        font: var(--dokk-style-subhead);
        cursor: pointer;
    }

    :global(.dokk-model-picker__trigger:focus-visible) {
        outline: var(--dokk-borderWidth-focusRing) solid
            var(--dokk-semantic-focusRing);
        outline-offset: var(--dokk-spacing-xxxs);
    }

    :global(.dokk-model-picker__trigger[data-disabled]),
    :global(.dokk-model-picker__trigger:disabled) {
        opacity: var(--dokk-opacity-disabled);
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
        padding: 0;
        overflow: hidden;
        border-radius: var(--dokk-radius-xl);
        border: var(--dokk-borderWidth-hairline) solid
            var(--dokk-comp-dialog-border);
        background: var(--dokk-comp-menu-bg);
        color: var(--dokk-comp-menu-fg);
        box-shadow: var(--dokk-elevation-shadow-level2);
    }
</style>
