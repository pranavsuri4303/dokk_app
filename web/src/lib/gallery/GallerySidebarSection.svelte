<script lang="ts">
  import Sidebar from '$components/organisms/Sidebar.svelte';
  import GallerySection from './GallerySection.svelte';
  import { GALLERY_SIDEBAR_CHATS } from './fixtures';

  let activeChatId = $state(GALLERY_SIDEBAR_CHATS[0]?.id ?? '');
  let search = $state('');

  const visibleChats = $derived(
    GALLERY_SIDEBAR_CHATS.filter((chat) =>
      chat.title.toLowerCase().includes(search.trim().toLowerCase()),
    ),
  );
</script>

<GallerySection id="sidebar" title="Sidebar">
  <p class="gallery__muted">
    Presentational sidebar with fixture chats. Loading uses Skeleton rows via
    chatsLoading.
  </p>
  <div class="gallery__sidebar-frame">
    <Sidebar
      chats={visibleChats}
      {activeChatId}
      {search}
      mobileOpen
      userName="Gallery"
      onselectchat={(id) => (activeChatId = id)}
      onsearch={(query) => (search = query)}
      onnewchat={() => undefined}
      onsettings={() => undefined}
      onsignout={() => undefined}
    />
  </div>
  <h3 class="gallery__subhead">Loading chats</h3>
  <div class="gallery__sidebar-frame">
    <Sidebar chats={[]} chatsLoading mobileOpen userName="Gallery" />
  </div>
  <h3 class="gallery__subhead">Empty chats</h3>
  <div class="gallery__sidebar-frame">
    <Sidebar chats={[]} mobileOpen userName="Gallery" />
  </div>
  <h3 class="gallery__subhead">Chats unavailable</h3>
  <div class="gallery__sidebar-frame">
    <Sidebar
      chats={[]}
      chatsError="Could not load chats."
      mobileOpen
      userName="Gallery"
      onretrychats={() => undefined}
    />
  </div>
</GallerySection>
