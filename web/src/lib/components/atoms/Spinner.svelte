<script lang="ts">
  let { size = 'md' }: {
    size?: 'sm' | 'md' | 'lg';
  } = $props();
</script>

<svg
  class="dokk-spinner"
  data-size={size}
  viewBox="0 0 24 24"
  fill="none"
  role="status"
  aria-label="Loading"
>
  <circle cx="12" cy="12" r="10" stroke="currentColor" stroke-width="2.5" stroke-dasharray="30 70" opacity="0.25" />
  <circle cx="12" cy="12" r="10" stroke="currentColor" stroke-width="2.5" stroke-dasharray="30 70" stroke-linecap="round" />
</svg>

<style>
  .dokk-spinner {
    flex-shrink: 0;
    animation: dokk-spin 0.9s linear infinite;
  }

  .dokk-spinner[data-size='sm'] {
    width: var(--dokk-iconSize-sm);
    height: var(--dokk-iconSize-sm);
  }
  .dokk-spinner[data-size='md'] {
    width: var(--dokk-iconSize-md);
    height: var(--dokk-iconSize-md);
  }
  .dokk-spinner[data-size='lg'] {
    width: var(--dokk-iconSize-lg);
    height: var(--dokk-iconSize-lg);
  }

  @keyframes dokk-spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>