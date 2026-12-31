<script lang="ts">
    import { Dialog } from "bits-ui";
    import SettingsNav from "./SettingsNav.svelte";
    import SettingsHeader from "./SettingsHeader.svelte";

    type SettingsSection = {
        id: string;
        label: string;
        description: string;
    };

    let {
        open = $bindable(false),
        density = "comfortable",
        sections = [],
        section = "",
        onselectsection,
        onclose,
        appearance,
        providers,
    }: {
        open?: boolean;
        density?: string;
        sections?: SettingsSection[];
        section?: string;
        onselectsection?: (id: string) => void;
        onclose?: () => void;
        appearance?: import("svelte").Snippet;
        providers?: import("svelte").Snippet;
    } = $props();

    const activeSection = $derived(
        sections.find((item) => item.id === section) ?? sections[0],
    );
</script>

<Dialog.Root
    bind:open
    onOpenChange={(next) => {
        if (!next) onclose?.();
    }}
>
    <Dialog.Portal>
        <Dialog.Overlay class="settings__overlay" />
        <Dialog.Content
            class="settings__content"
            data-density={density}
            aria-describedby="settings-dialog-description"
        >
            <Dialog.Title class="sr-only">Settings</Dialog.Title>
            <Dialog.Description
                id="settings-dialog-description"
                class="sr-only"
            >
                Workspace preferences for appearance and providers.
            </Dialog.Description>

            <div class="settings__layout">
                <SettingsNav {sections} {section} onselect={onselectsection} />

                <div class="settings__main">
                    <SettingsHeader
                        title={activeSection?.label ?? ""}
                        description={activeSection?.description ?? ""}
                    />

                    <div class="settings__panels" role="presentation">
                        {#each sections as item (item.id)}
                            <div
                                id={`settings-panel-${item.id}`}
                                class="settings__panel"
                                role="tabpanel"
                                aria-labelledby={`settings-nav-${item.id}`}
                                hidden={section !== item.id}
                                tabindex="0"
                            >
                                {#if item.id === "appearance"}
                                    {@render appearance?.()}
                                {:else if item.id === "providers"}
                                    {@render providers?.()}
                                {/if}
                            </div>
                        {/each}
                    </div>
                </div>
            </div>
        </Dialog.Content>
    </Dialog.Portal>
</Dialog.Root>

<style>
    :global(.settings__overlay) {
        position: fixed;
        inset: 0;
        z-index: var(--dokk-zIndex-overlay);
        background: color-mix(
            in srgb,
            var(--dokk-semantic-surfaceDim) 72%,
            transparent
        );
    }

    :global(.settings__content) {
        position: fixed;
        top: 50%;
        left: 50%;
        z-index: var(--dokk-zIndex-modal);
        display: flex;
        flex-direction: column;
        width: min(
            var(--dokk-layout-settings-width),
            calc(100vw - var(--dokk-spacing-lg))
        );
        height: min(
            var(--dokk-layout-settings-height),
            calc(100vh - var(--dokk-spacing-lg))
        );
        max-height: calc(100vh - var(--dokk-spacing-lg));
        transform: translate(-50%, -50%);
        padding: 0;
        border-radius: var(--dokk-radius-panel);
        border: var(--dokk-hairline-width) solid var(--dokk-comp-dialog-border);
        background: var(--dokk-comp-dialog-bg);
        color: var(--dokk-semantic-onSurface);
        box-shadow: var(--dokk-elevation-shadow-level3);
        overflow: hidden;
    }

    .settings__layout {
        display: grid;
        grid-template-columns: var(--dokk-layout-settings-navWidth) minmax(
                0,
                1fr
            );
        gap: var(--dokk-spacing-md);
        flex: 1;
        min-height: 0;
    }

    :global(.settings__content[data-density="compact"])
        :global(.settings-nav__item) {
        height: var(--dokk-density-rowHeight-compact);
    }

    :global(.settings__content[data-density="comfortable"])
        :global(.settings-nav__item) {
        height: var(--dokk-density-rowHeight-comfortable);
    }

    .settings__main {
        display: flex;
        flex-direction: column;
        min-width: 0;
        min-height: 0;
        border-radius: var(--dokk-radius-xl);
        background: var(--dokk-semantic-surface);
    }

    .settings__panels {
        flex: 1;
        min-height: 0;
        overflow: hidden;
    }

    .settings__panel {
        height: 100%;
        overflow-y: auto;
        padding: 0 var(--dokk-spacing-xl) var(--dokk-spacing-xl);
    }

    .settings__panel[hidden] {
        display: none;
    }

    @media (max-width: 767px) {
        :global(.settings__content) {
            top: 0;
            left: 0;
            width: 100vw;
            height: 100vh;
            max-height: 100vh;
            transform: none;
            border-radius: 0;
            padding: 0;
        }

        .settings__layout {
            grid-template-columns: 1fr;
            grid-template-rows: auto minmax(0, 1fr);
        }
    }
</style>
