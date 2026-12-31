<script lang="ts">
  import Input from '$components/atoms/Input.svelte';
  import IconButton from '$components/atoms/IconButton.svelte';
  import Dialog from '$components/molecules/Dialog.svelte';
  import DropdownMenu from '$components/molecules/DropdownMenu.svelte';
  import Tabs from '$components/molecules/Tabs.svelte';
  import Tooltip from '$components/molecules/Tooltip.svelte';
  import GallerySection from './GallerySection.svelte';
  import { OVERLAY_MENU_ITEMS, OVERLAY_TABS } from './fixtures';

  let dialogOpen = $state(false);
  let menuChoice = $state('None');
  let tabValue = $state('thread');
</script>

<GallerySection id="overlays" title="Overlays">
  <div class="gallery__row">
    <Dialog
      bind:open={dialogOpen}
      title="Rename chat"
      description="This stays in the current workspace."
      triggerLabel="Open dialog"
    >
      <Input value="Design review" label="Chat title" />
    </Dialog>
    <DropdownMenu
      label="Actions"
      items={OVERLAY_MENU_ITEMS}
      onselect={(id) => (menuChoice = id)}
    />
    <Tooltip text="Copy message">
      <IconButton icon="copy" label="Copy message" />
    </Tooltip>
    <span class="gallery__muted">Menu: {menuChoice}</span>
  </div>
  <Tabs bind:value={tabValue} tabs={OVERLAY_TABS}>
    {#snippet children(id)}
      <p>Active tab: {id}</p>
    {/snippet}
  </Tabs>
</GallerySection>
