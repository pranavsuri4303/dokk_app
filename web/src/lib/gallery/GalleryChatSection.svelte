<script lang="ts">
    import Skeleton from "$components/atoms/Skeleton.svelte";
    import ChatView from "$components/organisms/ChatView.svelte";
    import Composer from "$components/molecules/Composer.svelte";
    import type { AppMessage } from "$lib/api/types";
    import GallerySection from "./GallerySection.svelte";
    import { GALLERY_CHAT_MESSAGES, GALLERY_MODELS } from "./fixtures";

    let composerLog = $state("Send a gallery message to preview the composer.");
    let selectedModelId = $state("ollama:llama3");
    let chatMessages = $state<AppMessage[]>([...GALLERY_CHAT_MESSAGES]);
    let chatStreaming = $state(false);

    function sendChat(text: string) {
        const next: AppMessage = {
            id: `gallery-chat-${chatMessages.length + 1}`,
            role: "user",
            content: text,
            timestampSec: 1_767_225_600,
            done: true,
        };
        chatMessages = [...chatMessages, next];
        chatStreaming = false;
    }
</script>

<GallerySection id="chat" title="Chat thread">
    <h3 class="gallery__subhead">Chat view</h3>
    <div class="gallery__chat-frame">
        <ChatView
            title="Design review"
            messages={chatMessages}
            status="ready"
            error={null}
            streaming={chatStreaming}
            models={GALLERY_MODELS}
            {selectedModelId}
            onmodelchange={(id) => (selectedModelId = id)}
            onsend={sendChat}
            onstop={() => (chatStreaming = false)}
            onretry={() => undefined}
        />
    </div>
    <h3 class="gallery__subhead">Loading conversation</h3>
    <div
        class="gallery__thread"
        role="status"
        aria-label="Loading conversation"
    >
        <Skeleton width="40%" />
        <Skeleton />
        <Skeleton width="72%" />
    </div>
    <Composer
        onsend={(text) => (composerLog = text)}
        onstop={() => undefined}
    />
    <p class="gallery__muted">{composerLog}</p>
</GallerySection>
