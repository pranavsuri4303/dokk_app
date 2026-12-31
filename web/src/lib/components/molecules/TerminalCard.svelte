<script lang="ts">
  import TerminalBlock, {
    type TerminalBlockLabels,
  } from './TerminalBlock.svelte';

  let {
    command,
    cwd,
    home,
    output,
    exitCode,
    signal,
    running = false,
    background = false,
    maxLines,
    copyText,
    runStateDot = true,
    labels,
  }: {
    command: string;
    cwd?: string;
    home?: string;
    output?: string;
    exitCode?: number | null;
    signal?: string;
    running?: boolean;
    background?: boolean;
    maxLines?: number;
    copyText?: string;
    runStateDot?: boolean;
    labels?: TerminalBlockLabels;
  } = $props();
</script>

<TerminalBlock
  {command}
  {cwd}
  {home}
  {output}
  {exitCode}
  {signal}
  {running}
  {background}
  {maxLines}
  {copyText}
  {runStateDot}
  {labels}
  variant="tool"
/>
