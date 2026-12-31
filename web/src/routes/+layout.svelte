<script lang="ts">
  import { onMount } from 'svelte';
  import '../app.css';
  import { theme } from '$lib/stores/theme.svelte';
  import { preferences } from '$lib/stores/preferences.svelte';

  let { children } = $props();

  onMount(() => {
    theme.hydrate();
    preferences.hydrate();
  });
</script>

{@render children?.()}
