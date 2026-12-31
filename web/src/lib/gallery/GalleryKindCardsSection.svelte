<script lang="ts">
    import DiffCard from "$components/molecules/DiffCard.svelte";
    import ExitCodeBadge from "$components/molecules/ExitCodeBadge.svelte";
    import ReadCard from "$components/molecules/ReadCard.svelte";
    import SearchCard from "$components/molecules/SearchCard.svelte";
    import TerminalCard from "$components/molecules/TerminalCard.svelte";
    import ToolActivityRow from "$components/molecules/ToolActivityRow.svelte";
    import ToolCallTree from "$components/molecules/ToolCallTree.svelte";
    import ToolDetails from "$components/molecules/ToolDetails.svelte";
    import WebCard from "$components/molecules/WebCard.svelte";
    import GallerySection from "./GallerySection.svelte";
    import {
        GALLERY_DIFF_LINES,
        GALLERY_READ_LINES,
        GALLERY_SEARCH_FILES,
        GALLERY_SEARCH_PATHS,
        GALLERY_TERMINAL_SUCCESS,
        GALLERY_TOOL_DETAILS,
        GALLERY_WEB_SOURCES,
    } from "./specimens";

    let omitted = $state(2);
</script>

<GallerySection id="kinds" title="Kind cards">
    <h3 class="gallery__subhead">Read card</h3>
    <ReadCard
        title="design/tokens.json"
        lang="json"
        lines={GALLERY_READ_LINES}
        totalLines={24}
    />
    <h3 class="gallery__subhead">Diff card</h3>
    <DiffCard title="gallery.ts" lang="ts" lines={GALLERY_DIFF_LINES} />
    <h3 class="gallery__subhead">Search matches</h3>
    <SearchCard kind="matches" files={GALLERY_SEARCH_FILES} />
    <h3 class="gallery__subhead">Search paths</h3>
    <SearchCard kind="paths" paths={GALLERY_SEARCH_PATHS} />
    <h3 class="gallery__subhead">Web search</h3>
    <WebCard
        kind="search"
        answer="Dokk tokens own spacing, type, and component anatomy."
        sources={GALLERY_WEB_SOURCES}
    />
    <h3 class="gallery__subhead">Web fetch</h3>
    <WebCard
        kind="fetch"
        url="https://example.com/dokk/tokens"
        statusCode={200}
        answer="Tokens generate CSS custom properties for the web app."
    />
    <h3 class="gallery__subhead">Tool details</h3>
    <ToolDetails caption="Call details" items={GALLERY_TOOL_DETAILS} />
    <h3 class="gallery__subhead">Tool call tree</h3>
    <ToolCallTree {omitted} onShowMore={() => (omitted = 0)}>
        <ToolActivityRow kind="tool" summary="read_file · tokens.json" />
        {#snippet nested()}
            <ToolActivityRow kind="tool" summary="grep · semantic.dark" />
        {/snippet}
    </ToolCallTree>
    <h3 class="gallery__subhead">Exit code</h3>
    <div class="gallery__row">
        <ExitCodeBadge label="exit 1" />
        <ExitCodeBadge label="signal SIGTERM" />
    </div>
    <h3 class="gallery__subhead">Terminal card</h3>
    <TerminalCard
        command="git status --short"
        cwd="/Users/pranav/Developer/dokk_app"
        output={GALLERY_TERMINAL_SUCCESS}
        exitCode={0}
    />
</GallerySection>
