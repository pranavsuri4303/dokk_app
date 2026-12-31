<script lang="ts">
  let {
    href,
    external = false,
    children
  }: {
    href: string;
    external?: boolean;
    children?: import('svelte').Snippet;
  } = $props();
</script>

<a
  class="dokk-link"
  {href}
  target={external ? '_blank' : undefined}
  rel={external ? 'noreferrer' : undefined}
>
  {@render children?.()}
</a>

<style>
  .dokk-link {
    color: var(--dokk-semantic-accent);
    font: var(--dokk-style-bodyStrong);
    text-decoration: none;
  }

  .dokk-link:hover,
  .dokk-link:focus-visible {
    text-decoration: underline dotted;
    text-underline-offset: var(--dokk-spacing-hair);
  }
</style>
