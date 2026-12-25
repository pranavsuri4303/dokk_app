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
    font: var(--dokk-style-body);
    text-decoration: none;
  }

  .dokk-link:hover {
    text-decoration: underline;
  }
</style>
