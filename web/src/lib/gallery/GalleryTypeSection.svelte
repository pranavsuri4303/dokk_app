<script lang="ts">
  import Badge from '$components/atoms/Badge.svelte';
  import Code from '$components/atoms/Code.svelte';
  import Kbd from '$components/atoms/Kbd.svelte';
  import Link from '$components/atoms/Link.svelte';
  import GallerySection from './GallerySection.svelte';
  import { BADGE_VARIANTS } from './fixtures';
</script>

<GallerySection id="type" title="Type">
  <div class="gallery__row">
    {#each BADGE_VARIANTS as variant (variant)}
      <Badge {variant}>{variant}</Badge>
    {/each}
  </div>
  <div class="gallery__row">
    <Kbd>⌘</Kbd>
    <Kbd>K</Kbd>
    <Code>tokens.json</Code>
    <Link href="#gallery-type">Jump to type</Link>
    <Link href="https://lucide.dev" external>Lucide</Link>
  </div>
</GallerySection>
