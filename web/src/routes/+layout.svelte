<script lang="ts">
  import { onMount } from 'svelte';
  import '../app.css';
  import { theme } from '$lib/stores/theme.svelte';

  let { children } = $props();

  onMount(() => {
    theme.hydrate();
  });
</script>

{@render children?.()}
