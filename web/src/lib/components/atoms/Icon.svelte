<script lang="ts">
  import {
    dokkIconNodes,
    type DokkIconName,
    type DokkIconNode
  } from '$lib/icons/catalog';

  let {
    name,
    size = 'md',
    tone = 'default'
  }: {
    name: DokkIconName;
    size?: 'xs' | 'compact' | 'sm' | 'md' | 'lg' | 'xl' | 'display';
    tone?: 'default' | 'muted' | 'accent' | 'danger' | 'success' | 'warning';
  } = $props();

  const nodes = $derived(dokkIconNodes[name] ?? []);
</script>

{#snippet nodeEl(node: DokkIconNode)}
  {#if node.t === 'path'}
    <path d={node.d} />
  {:else if node.t === 'circle'}
    <circle cx={node.cx} cy={node.cy} r={node.r} />
  {:else if node.t === 'rect'}
    <rect
      x={node.x}
      y={node.y}
      width={node.width}
      height={node.height}
      rx={node.rx}
      ry={node.ry}
    />
  {:else if node.t === 'line'}
    <line x1={node.x1} y1={node.y1} x2={node.x2} y2={node.y2} />
  {:else if node.t === 'ellipse'}
    <ellipse cx={node.cx} cy={node.cy} rx={node.rx} ry={node.ry} />
  {/if}
{/snippet}

{#if nodes.length > 0}
  <svg
    class="dokk-icon"
    data-size={size}
    data-tone={tone}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="2"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
  >
    {#each nodes as node (JSON.stringify(node))}
      {@render nodeEl(node)}
    {/each}
  </svg>
{/if}

<style>
  .dokk-icon {
    flex-shrink: 0;
    color: inherit;
  }

  .dokk-icon[data-tone='muted'] {
    color: var(--dokk-semantic-onSurfaceMuted);
  }
  .dokk-icon[data-tone='accent'] {
    color: var(--dokk-semantic-accent);
  }
  .dokk-icon[data-tone='danger'] {
    color: var(--dokk-semantic-onStatusDanger);
  }
  .dokk-icon[data-tone='success'] {
    color: var(--dokk-semantic-onStatusSuccess);
  }
  .dokk-icon[data-tone='warning'] {
    color: var(--dokk-semantic-onStatusWarn);
  }

  .dokk-icon[data-size='xs'] {
    width: var(--dokk-iconSize-xs);
    height: var(--dokk-iconSize-xs);
  }
  .dokk-icon[data-size='compact'] {
    width: var(--dokk-iconSize-compact);
    height: var(--dokk-iconSize-compact);
  }
  .dokk-icon[data-size='sm'] {
    width: var(--dokk-iconSize-sm);
    height: var(--dokk-iconSize-sm);
  }
  .dokk-icon[data-size='md'] {
    width: var(--dokk-iconSize-md);
    height: var(--dokk-iconSize-md);
  }
  .dokk-icon[data-size='lg'] {
    width: var(--dokk-iconSize-lg);
    height: var(--dokk-iconSize-lg);
  }
  .dokk-icon[data-size='xl'] {
    width: var(--dokk-iconSize-xl);
    height: var(--dokk-iconSize-xl);
  }
  .dokk-icon[data-size='display'] {
    width: var(--dokk-iconSize-display);
    height: var(--dokk-iconSize-display);
  }
</style>
