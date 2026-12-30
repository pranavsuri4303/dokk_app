<script lang="ts">
  import { parseFileTokens } from '$lib/files/kind';
  import FilePathLink from './FilePathLink.svelte';

  let {
    text = '',
    onopenfile
  }: {
    text: string;
    onopenfile?: (path: string, line: number | null) => void;
  } = $props();

  const segments = $derived(parseFileTokens(text));
</script>

{#each segments as segment}
  {#if segment.type === 'link' && segment.path}
    <FilePathLink path={segment.path} line={segment.line} {onopenfile} />
  {:else}
    {segment.text}
  {/if}
{/each}
