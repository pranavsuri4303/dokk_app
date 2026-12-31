<script lang="ts">
    import { Dialog } from "bits-ui";
    import IconButton from "../atoms/IconButton.svelte";

    let {
        title = "",
        description = "",
    }: {
        title?: string;
        description?: string;
    } = $props();
</script>

<header class="settings-header">
    <div class="settings-header__text">
        <h2 class="settings-header__title">{title}</h2>
        <p class="settings-header__description">{description}</p>
    </div>
    <Dialog.Close>
        {#snippet child({ props })}
            <IconButton
                icon="x"
                label="Close settings"
                variant="ghost"
                size="sm"
                {...props}
            />
        {/snippet}
    </Dialog.Close>
</header>

<style>
    .settings-header {
        display: flex;
        align-items: flex-start;
        justify-content: space-between;
        gap: var(--dokk-spacing-sm);
        min-height: calc(
            var(--dokk-spacing-lgPlus) + var(--dokk-spacing-xl) +
                var(--dokk-spacing-snug)
        );
        padding: var(--dokk-spacing-lgPlus) var(--dokk-spacing-mdPlus)
            var(--dokk-spacing-sm) var(--dokk-spacing-snug);
        flex-shrink: 0;
    }

    .settings-header__text {
        min-width: 0;
    }

    .settings-header__title {
        margin: 0;
        font-family: var(--dokk-font-family-system);
        font-size: var(--dokk-font-size-bodyLarge);
        font-weight: var(--dokk-font-weight-medium);
        line-height: var(--dokk-lineHeight-body);
        color: var(--dokk-semantic-onSurface);
    }

    .settings-header__description {
        margin: var(--dokk-spacing-xs) 0 0;
        font: var(--dokk-style-body);
        color: var(--dokk-semantic-onSurfaceSecondary);
    }
</style>
