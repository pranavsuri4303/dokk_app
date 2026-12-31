<script lang="ts">
  import Button from '$components/atoms/Button.svelte';
  import Icon from '$components/atoms/Icon.svelte';
  import GallerySection from './GallerySection.svelte';
  import { BUTTON_SIZES, BUTTON_VARIANTS } from './fixtures';

  let clickCount = $state(0);
</script>

<GallerySection id="buttons" title="Buttons">
  {#each BUTTON_VARIANTS as variant (variant)}
    <div class="gallery__row">
      {#each BUTTON_SIZES as size (size)}
        <Button {variant} {size}>{variant} {size}</Button>
      {/each}
      <Button {variant} disabled>Disabled</Button>
      <Button {variant} loading>Loading</Button>
    </div>
  {/each}
  <div class="gallery__row">
    <Button onclick={() => (clickCount += 1)}>Clicked {clickCount}</Button>
    <Button variant="secondary">
      <Icon name="plus" size="sm" />
      New chat
    </Button>
    <span class="gallery__muted">Live click target</span>
  </div>
</GallerySection>
