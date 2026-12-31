<script lang="ts">
    import SidebarTerminalChrome from "$components/organisms/SidebarTerminalChrome.svelte";
    import GallerySection from "./GallerySection.svelte";
    import { GALLERY_SIDEBAR_SCREEN } from "./specimens";
</script>

<GallerySection id="sidebar-terminal" title="Sidebar terminal">
    <h3 class="gallery__subhead">Empty</h3>
    <div class="gallery__sidebar-frame">
        <SidebarTerminalChrome fixture="missing" onnew={() => undefined} />
    </div>
    <h3 class="gallery__subhead">Status</h3>
    <div class="gallery__sidebar-frame">
        <SidebarTerminalChrome
            fixture="connecting"
            screenText={GALLERY_SIDEBAR_SCREEN}
        />
    </div>
    <h3 class="gallery__subhead">Error</h3>
    <div class="gallery__sidebar-frame">
        <SidebarTerminalChrome
            fixture="error"
            screenText={GALLERY_SIDEBAR_SCREEN}
            errorMessage="The terminal host closed the session."
            onretry={() => undefined}
        />
    </div>
</GallerySection>
