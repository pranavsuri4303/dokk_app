<script lang="ts">
  let {
    width = '100%',
    height = 'var(--dokk-spacing-md)'
  }: {
    width?: string;
    height?: string;
  } = $props();
</script>

<span class="dokk-skeleton" style:width style:height aria-hidden="true"></span>

<style>
  .dokk-skeleton {
    display: block;
    border-radius: var(--dokk-radius-sm);
    background: var(--dokk-semantic-surfaceContainerHigh);
    animation: dokk-skeleton-pulse 1.2s ease-in-out infinite;
  }

  @keyframes dokk-skeleton-pulse {
    50% {
      opacity: 0.55;
    }
  }
</style>
