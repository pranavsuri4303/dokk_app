<script lang="ts">
  import type { Snippet } from 'svelte';

  let {
    id,
    title,
    children,
  }: {
    id: string;
    title: string;
    children: Snippet;
  } = $props();
</script>

<section class="gallery__section" aria-labelledby={`gallery-${id}`}>
  <h2 id={`gallery-${id}`}>{title}</h2>
  {@render children()}
</section>
