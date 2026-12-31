<script lang="ts">
    import SearchField from "$components/molecules/SearchField.svelte";
    import ThemeSwitch from "$components/molecules/ThemeSwitch.svelte";
    import GalleryApprovalsSection from "$lib/gallery/GalleryApprovalsSection.svelte";
    import GalleryBubblesSection from "$lib/gallery/GalleryBubblesSection.svelte";
    import GalleryButtonsSection from "$lib/gallery/GalleryButtonsSection.svelte";
    import GalleryChatSection from "$lib/gallery/GalleryChatSection.svelte";
    import GalleryChoicesSection from "$lib/gallery/GalleryChoicesSection.svelte";
    import GalleryFeedbackSection from "$lib/gallery/GalleryFeedbackSection.svelte";
    import GalleryFieldsSection from "$lib/gallery/GalleryFieldsSection.svelte";
    import GalleryFilesSection from "$lib/gallery/GalleryFilesSection.svelte";
    import GalleryIconsSection from "$lib/gallery/GalleryIconsSection.svelte";
    import GalleryKindCardsSection from "$lib/gallery/GalleryKindCardsSection.svelte";
    import GalleryModelsSection from "$lib/gallery/GalleryModelsSection.svelte";
    import GalleryOverlaysSection from "$lib/gallery/GalleryOverlaysSection.svelte";
    import GallerySettingsSection from "$lib/gallery/GallerySettingsSection.svelte";
    import GallerySidebarSection from "$lib/gallery/GallerySidebarSection.svelte";
    import GallerySidebarTerminalSection from "$lib/gallery/GallerySidebarTerminalSection.svelte";
    import GalleryTerminalSection from "$lib/gallery/GalleryTerminalSection.svelte";
    import GalleryToolsSection from "$lib/gallery/GalleryToolsSection.svelte";
    import GalleryTypeSection from "$lib/gallery/GalleryTypeSection.svelte";
    import { GALLERY_SECTIONS } from "$lib/gallery/fixtures";
    import "$lib/gallery/gallery.css";

    let filter = $state("");
    const query = $derived(filter.trim().toLowerCase());

    function visible(id: string) {
        if (!query) return true;
        const section = GALLERY_SECTIONS.find((item) => item.id === id);
        if (!section) return false;
        return `${section.label} ${section.keys}`.toLowerCase().includes(query);
    }
</script>

<svelte:head>
    <title>Dokk gallery</title>
</svelte:head>

<div class="gallery">
    <header class="gallery__header">
        <div>
            <p class="gallery__kicker">Visual approval</p>
            <h1 class="gallery__title">Components and variants</h1>
        </div>
        <ThemeSwitch />
    </header>

    <div class="gallery__body">
        <nav class="gallery__nav" aria-label="Gallery sections">
            <SearchField
                bind:value={filter}
                placeholder="Filter atoms"
                ariaLabel="Filter gallery"
            />
            {#each GALLERY_SECTIONS as section (section.id)}
                {#if visible(section.id)}
                    <a
                        class="gallery__nav-link"
                        href={`#gallery-${section.id}`}
                    >
                        {section.label}
                    </a>
                {/if}
            {/each}
        </nav>

        <div class="gallery__main">
            {#if visible("buttons")}<GalleryButtonsSection />{/if}
            {#if visible("icons")}<GalleryIconsSection />{/if}
            {#if visible("fields")}<GalleryFieldsSection />{/if}
            {#if visible("choices")}<GalleryChoicesSection />{/if}
            {#if visible("type")}<GalleryTypeSection />{/if}
            {#if visible("feedback")}<GalleryFeedbackSection />{/if}
            {#if visible("overlays")}<GalleryOverlaysSection />{/if}
            {#if visible("sidebar")}<GallerySidebarSection />{/if}
            {#if visible("chat")}<GalleryChatSection />{/if}
            {#if visible("bubbles")}<GalleryBubblesSection />{/if}
            {#if visible("tools")}<GalleryToolsSection />{/if}
            {#if visible("kinds")}<GalleryKindCardsSection />{/if}
            {#if visible("terminal")}<GalleryTerminalSection />{/if}
            {#if visible("sidebar-terminal")}<GallerySidebarTerminalSection
                />{/if}
            {#if visible("models")}<GalleryModelsSection />{/if}
            {#if visible("approvals")}<GalleryApprovalsSection />{/if}
            {#if visible("files")}<GalleryFilesSection />{/if}
            {#if visible("settings")}<GallerySettingsSection />{/if}
        </div>
    </div>
</div>
