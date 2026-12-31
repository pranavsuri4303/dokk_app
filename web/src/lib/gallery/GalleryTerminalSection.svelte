<script lang="ts">
    import TerminalBlock from "$components/molecules/TerminalBlock.svelte";
    import TerminalCard from "$components/molecules/TerminalCard.svelte";
    import GallerySection from "./GallerySection.svelte";
    import {
        GALLERY_TERMINAL_CAPPED,
        GALLERY_TERMINAL_FAIL,
        GALLERY_TERMINAL_SIGNAL,
        GALLERY_TERMINAL_STREAM,
        GALLERY_TERMINAL_SUCCESS,
        GALLERY_TERMINAL_WRAP,
    } from "./specimens";
</script>

<GallerySection id="terminal" title="Terminal block">
    <h3 class="gallery__subhead">Running empty</h3>
    <TerminalBlock command="npm run build" running />
    <h3 class="gallery__subhead">Streaming</h3>
    <TerminalBlock
        command="npm run check"
        output={GALLERY_TERMINAL_STREAM}
        running
    />
    <h3 class="gallery__subhead">Success</h3>
    <TerminalBlock
        command="git status --short"
        cwd="/Users/pranav/Developer/dokk_app"
        output={GALLERY_TERMINAL_SUCCESS}
        exitCode={0}
    />
    <h3 class="gallery__subhead">Exit 1</h3>
    <TerminalBlock
        command="npm test"
        output={GALLERY_TERMINAL_FAIL}
        exitCode={1}
    />
    <h3 class="gallery__subhead">Signal</h3>
    <TerminalBlock
        command="sleep 30"
        output={GALLERY_TERMINAL_SIGNAL}
        signal="SIGTERM"
    />
    <h3 class="gallery__subhead">No output</h3>
    <TerminalBlock command="true" output="" exitCode={0} />
    <h3 class="gallery__subhead">Capped</h3>
    <TerminalBlock
        command="seq 1 20"
        output={GALLERY_TERMINAL_CAPPED}
        exitCode={0}
    />
    <h3 class="gallery__subhead">Tool-card wrap</h3>
    <TerminalCard
        command={GALLERY_TERMINAL_WRAP}
        output={GALLERY_TERMINAL_WRAP}
        exitCode={0}
    />
</GallerySection>
