<script lang="ts">
    import Icon from "../atoms/Icon.svelte";
    import IconButton from "../atoms/IconButton.svelte";

    let {
        onreload,
        onclose,
    }: {
        onreload?: () => void;
        onclose?: () => void;
    } = $props();
</script>

<header class="dokk-files-header">
    <div class="dokk-files-header__title">
        <Icon name="folder" size="sm" />
        <span>Files</span>
    </div>
    <div class="dokk-files-header__actions">
        <IconButton
            icon="refresh"
            label="Reload files"
            size="sm"
            onclick={onreload}
        />
        <IconButton icon="x" label="Close files" size="sm" onclick={onclose} />
    </div>
</header>

<style>
    .dokk-files-header {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: var(--dokk-spacing-sm);
        padding: var(--dokk-spacing-sm) var(--dokk-spacing-md);
        border-bottom: var(--dokk-hairline-width) solid
            var(--dokk-semantic-surfaceContainerHigh);
    }

    .dokk-files-header__title {
        display: flex;
        align-items: center;
        gap: var(--dokk-spacing-sm);
        font: var(--dokk-style-bodyStrong);
        color: var(--dokk-semantic-onSurface);
    }

    .dokk-files-header__actions {
        display: flex;
        align-items: center;
        gap: var(--dokk-spacing-xs);
    }
</style>
