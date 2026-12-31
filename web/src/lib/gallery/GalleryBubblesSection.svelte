<script lang="ts">
    import ChatBubble from "$components/molecules/ChatBubble.svelte";
    import Markdown from "$components/molecules/Markdown.svelte";
    import ThinkRow from "$components/molecules/ThinkRow.svelte";
    import TextShimmer from "$components/molecules/TextShimmer.svelte";
    import BackToBottom from "$components/molecules/BackToBottom.svelte";
    import GallerySection from "./GallerySection.svelte";
    import {
        GALLERY_ASSISTANT_MARKDOWN,
        GALLERY_THINK_REASONING,
        GALLERY_THINK_RUNNING,
        GALLERY_USER_BUBBLE,
    } from "./specimens";

    let backLog = $state("Follow-tail is released.");
</script>

<GallerySection id="bubbles" title="Bubbles and process">
    <div class="gallery__thread">
        <ChatBubble role="user">{GALLERY_USER_BUBBLE}</ChatBubble>
        <ThinkRow reasoning={GALLERY_THINK_REASONING} />
        <ThinkRow reasoning={GALLERY_THINK_RUNNING} streaming />
        <ChatBubble role="assistant">
            <Markdown text={GALLERY_ASSISTANT_MARKDOWN} />
        </ChatBubble>
    </div>
    <h3 class="gallery__subhead">Text shimmer</h3>
    <div class="gallery__row">
        <TextShimmer>Idle label</TextShimmer>
        <TextShimmer active>Thinking…</TextShimmer>
    </div>
    <h3 class="gallery__subhead">Back to bottom</h3>
    <div class="gallery__row">
        <BackToBottom
            onclick={() => (backLog = "Jumped to the latest turn.")}
        />
    </div>
    <p class="gallery__muted">{backLog}</p>
</GallerySection>
