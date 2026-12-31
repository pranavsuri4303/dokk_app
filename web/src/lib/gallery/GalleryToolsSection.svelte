<script lang="ts">
    import ToolActivityRow from "$components/molecules/ToolActivityRow.svelte";
    import ToolIoCard from "$components/molecules/ToolIoCard.svelte";
    import GallerySection from "./GallerySection.svelte";
    import {
        GALLERY_CITATION_OUTPUT,
        GALLERY_CITATION_SUMMARY,
        GALLERY_TOOL_INPUT,
        GALLERY_TOOL_OUTPUT,
        GALLERY_TOOL_SUMMARY,
    } from "./specimens";
</script>

<GallerySection id="tools" title="Tool process rows">
    <div class="gallery__thread">
        <ToolActivityRow kind="tool" summary={GALLERY_TOOL_SUMMARY} />
        <ToolActivityRow kind="tool" summary={GALLERY_TOOL_SUMMARY} expanded>
            {GALLERY_TOOL_OUTPUT}
        </ToolActivityRow>
        <ToolActivityRow kind="citation" summary={GALLERY_CITATION_SUMMARY} />
        <ToolActivityRow
            kind="citation"
            summary={GALLERY_CITATION_SUMMARY}
            expanded
        >
            {GALLERY_CITATION_OUTPUT}
        </ToolActivityRow>
    </div>
    <h3 class="gallery__subhead">IN/OUT fallback</h3>
    <ToolIoCard input={GALLERY_TOOL_INPUT} output={GALLERY_TOOL_OUTPUT} />
    <h3 class="gallery__subhead">OUT only</h3>
    <ToolIoCard output={GALLERY_TOOL_OUTPUT} />
</GallerySection>
