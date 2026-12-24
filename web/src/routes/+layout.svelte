<script lang="ts">
  import AppShell from '$components/organisms/AppShell.svelte';
  import '../app.css';

  let { children } = $props();
</script>

<AppShell>
  {@render children?.()}
</AppShell>