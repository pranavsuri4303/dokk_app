<script lang="ts">
  import Icon from '$components/atoms/Icon.svelte';
  import IconButton from '$components/atoms/IconButton.svelte';
  import GallerySection from './GallerySection.svelte';
  import {
    BUTTON_SIZES,
    BUTTON_VARIANTS,
    ICON_SIZES,
    ICON_TONES,
  } from './fixtures';

  let iconClickCount = $state(0);
  let panelOpen = $state(true);
</script>

<GallerySection id="icons" title="Icons">
  <div class="gallery__row">
    {#each ICON_TONES as tone (tone)}
      <span class="gallery__icon-sample">
        <Icon name="sparkles" size="md" {tone} />
        {tone}
      </span>
    {/each}
  </div>
  <div class="gallery__row">
    {#each ICON_SIZES as size (size)}
      <Icon name="search" {size} tone="muted" />
    {/each}
  </div>
  <div class="gallery__row">
    {#each BUTTON_VARIANTS as variant (variant)}
      {#each BUTTON_SIZES as size (size)}
        <IconButton icon="plus" label={`${variant} ${size}`} {variant} {size} />
      {/each}
      <IconButton
        icon="plus"
        label={`${variant} disabled`}
        {variant}
        disabled
      />
      <IconButton icon="plus" label={`${variant} loading`} {variant} loading />
    {/each}
  </div>
  <div class="gallery__row">
    <IconButton icon="arrowLeft" label="Back" />
    <IconButton icon="arrowRight" label="Forward" />
    <IconButton icon="search" label="Search" />
    <IconButton icon="more" label="More" />
    <IconButton
      icon="panelLeft"
      label="Toggle panel"
      pressed={panelOpen}
      onclick={() => (panelOpen = !panelOpen)}
    />
    <IconButton
      icon="copy"
      label="Copy"
      onclick={() => (iconClickCount += 1)}
    />
    <IconButton
      icon="send"
      label="Send"
      variant="primary"
      size="lg"
      shape="circle"
    />
    <IconButton icon="mic" label="Voice" size="lg" shape="circle" />
    <span class="gallery__muted">
      Clicks: {iconClickCount} · Panel: {panelOpen ? 'open' : 'closed'}
    </span>
  </div>
</GallerySection>
