<script lang="ts">
  import type { Attachment } from 'svelte/attachments';
  import { parseAnsiLines, type AnsiLine, type AnsiStyle } from '$lib/terminal/ansi';
  import { headTailCap } from '$lib/terminal/headTailCap';
  import Pill from './Pill.svelte';
  import StateDot, { type StateDotState } from './StateDot.svelte';

  export const DEFAULT_TERMINAL_MAX_LINES = 16;

  export interface TerminalBlockLabels {
    commandLine: (line: number) => string;
    signal: (signal: string) => string;
    exitCode: (exitCode: number) => string;
    noExitCode: string;
    running: string;
    failed: string;
    done: string;
    copy: string;
    copied: string;
    noOutput: string;
    collapseAria: string;
    collapse: string;
    expandAria: (hidden: number) => string;
    expand: (hidden: number) => string;
  }

  const DEFAULT_LABELS: TerminalBlockLabels = {
    commandLine: (line) => `Command line ${line}`,
    signal: (signal) => `signal ${signal}`,
    exitCode: (exitCode) => `exit code ${exitCode}`,
    noExitCode: 'no exit code',
    running: 'Running',
    failed: 'Failed',
    done: 'Done',
    copy: 'Copy',
    copied: 'Copied',
    noOutput: 'No output',
    collapseAria: 'Collapse output',
    collapse: 'Collapse',
    expandAria: (hidden) => `Expand ${hidden} more lines`,
    expand: (hidden) => `… ${hidden} more lines`
  };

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
    variant = 'block',
    labels = DEFAULT_LABELS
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
    variant?: 'block' | 'tool';
    labels?: TerminalBlockLabels;
  } = $props();

  let expanded = $state(false);
  let copied = $state(false);
  let copyPending = false;
  let copyTimer: ReturnType<typeof setTimeout> | undefined;
  let copyEpoch = 0;

  const lineCap = $derived(
    maxLines ?? (variant === 'tool' ? Infinity : DEFAULT_TERMINAL_MAX_LINES)
  );
  const text = $derived(output ?? '');
  const lines = $derived.by(() => {
    const parsed = parseAnsiLines(text);
    const last = parsed[parsed.length - 1];
    const terminated =
      parsed.length > 1 &&
      last !== undefined &&
      last.every((span) => span.text === '');
    return terminated ? parsed.slice(0, -1) : parsed;
  });
  const commandLines = $derived.by(() => {
    const body = command.endsWith('\n') ? command.slice(0, -1) : command;
    return body.split('\n');
  });
  const empty = $derived(
    lines.every((line) => line.every((span) => span.text.trim() === ''))
  );
  const cap = $derived(headTailCap(lines.length, lineCap, expanded));
  const status = $derived(background ? undefined : statusText(exitCode, signal, labels));
  const run = $derived(runState(running, exitCode, signal, labels));
  const showState = $derived(runStateDot && (!background || running));
  const body = $derived(!background && (!running || !empty));
  const showCopy = $derived(
    copyText !== undefined || (!background && !running && !empty)
  );
  const visibleHead = $derived(cap.capped ? lines.slice(0, cap.headLines) : lines);
  const visibleTail = $derived(
    cap.capped ? lines.slice(lines.length - cap.tailLines) : []
  );

  const retainCopy: Attachment = () => {
    return () => {
      copyEpoch += 1;
      copyPending = false;
      if (copyTimer !== undefined) clearTimeout(copyTimer);
    };
  };

  function promptLabel(path: string, homeDir: string | undefined): string {
    const trimmed = path.replace(/[/\\]+$/, '');
    if (homeDir !== undefined && trimmed === homeDir.replace(/[/\\]+$/, ''))
      return '~';
    const segment = trimmed.split(/[/\\]/).pop();
    return segment === undefined || segment === '' ? path : segment;
  }

  function statusText(
    code: number | null | undefined,
    sig: string | undefined,
    copy: TerminalBlockLabels
  ): string | undefined {
    if (sig !== undefined) return copy.signal(sig);
    if (code === null) return copy.noExitCode;
    if (code !== undefined && code !== 0) return copy.exitCode(code);
    return undefined;
  }

  function runState(
    isRunning: boolean,
    code: number | null | undefined,
    sig: string | undefined,
    copy: TerminalBlockLabels
  ): { state: StateDotState; label: string } {
    if (isRunning) return { state: 'ongoing', label: copy.running };
    if (statusText(code, sig, copy) !== undefined)
      return { state: 'error', label: copy.failed };
    return { state: 'done', label: copy.done };
  }

  function commandScrollport(label: string, textValue: string): Attachment {
    return (element) => {
      void textValue;
      const node = element as HTMLElement;
      const measure = () => {
        const overflow = node.scrollWidth > node.clientWidth;
        if (overflow) {
          node.tabIndex = 0;
          node.setAttribute('role', 'group');
          node.setAttribute('aria-label', label);
        } else {
          node.removeAttribute('tabindex');
          node.removeAttribute('role');
          node.removeAttribute('aria-label');
        }
      };
      measure();
      const observer =
        typeof ResizeObserver === 'undefined'
          ? undefined
          : new ResizeObserver(measure);
      observer?.observe(node);
      const fonts = node.ownerDocument.fonts;
      fonts?.addEventListener('loadingdone', measure);
      return () => {
        observer?.disconnect();
        fonts?.removeEventListener('loadingdone', measure);
      };
    };
  }

  async function onCopy() {
    if (copied || copyPending) return;
    const epoch = copyEpoch;
    copyPending = true;
    try {
      await navigator.clipboard.writeText(copyText ?? text);
      if (epoch !== copyEpoch) return;
      copyPending = false;
      copied = true;
      copyTimer = setTimeout(() => {
        copyTimer = undefined;
        copied = false;
      }, 1000);
    } catch {
      if (epoch !== copyEpoch) return;
      copyPending = false;
    }
  }

  function toggleExpanded() {
    expanded = !expanded;
  }

  function spanStyle(style: AnsiStyle): string {
    const parts: string[] = [];
    if (style.color !== undefined) parts.push(`color:${style.color}`);
    if (style.backgroundColor !== undefined)
      parts.push(`background-color:${style.backgroundColor}`);
    if (style.fontWeight !== undefined) parts.push(`font-weight:${style.fontWeight}`);
    if (style.opacity !== undefined) parts.push(`opacity:${style.opacity}`);
    if (style.fontStyle !== undefined) parts.push(`font-style:${style.fontStyle}`);
    if (style.textDecoration !== undefined)
      parts.push(`text-decoration:${style.textDecoration}`);
    if (style.visibility !== undefined) parts.push(`visibility:${style.visibility}`);
    return parts.join(';');
  }
</script>

{#snippet ansiLine(line: AnsiLine)}
  {#each line as span, spanIndex (spanIndex)}
    {#if span.style}
      <span style={spanStyle(span.style)}>{span.text}</span>
    {:else}
      {span.text}
    {/if}
  {/each}
{/snippet}

<div
  class="dokk-terminal-block"
  {@attach retainCopy}
  data-terminal=""
  data-variant={variant}
  data-running={running ? '' : undefined}
  data-body={body ? '' : undefined}
>
  <div class="dokk-terminal-block__banner" data-terminal-banner="">
    <div class="dokk-terminal-block__prompt">
      {#if showState}
        <span class="dokk-terminal-block__state-label" data-terminal-state-label=""
          >{run.label}</span
        >
      {/if}
      {#each commandLines as line, index (index)}
        <div class="dokk-terminal-block__prompt-line">
          {#if index === 0 && showState}
            <span class="dokk-terminal-block__run-state">
              <StateDot state={run.state} />
            </span>
          {/if}
          <span class="dokk-terminal-block__cwd" data-terminal-prompt="">
            {index > 0 || cwd === undefined ? '$' : promptLabel(cwd, home)}
          </span>
          <span
            class="dokk-terminal-block__command"
            data-command-text=""
            {@attach commandScrollport(labels.commandLine(index + 1), line)}
            >{line}</span
          >
        </div>
      {/each}
    </div>
    {#if status !== undefined}
      <span class="dokk-terminal-block__status">
        <Pill>{status}</Pill>
      </span>
    {/if}
    {#if showCopy}
      <button type="button" class="dokk-terminal-block__copy" onclick={onCopy}>
        {copied ? labels.copied : labels.copy}
      </button>
    {/if}
  </div>
  {#if body}
    {#if empty}
      <div class="dokk-terminal-block__empty">{labels.noOutput}</div>
    {:else}
      <div class="dokk-terminal-block__output" data-terminal-output="">
        {#each visibleHead as line, index (index)}
          <div class="dokk-terminal-block__line">{@render ansiLine(line)}</div>
        {/each}
        {#if cap.hidden > 0}
          <button
            type="button"
            class="dokk-terminal-block__expand"
            aria-expanded={expanded}
            aria-label={expanded ? labels.collapseAria : labels.expandAria(cap.hidden)}
            onclick={toggleExpanded}
          >
            {expanded ? labels.collapse : labels.expand(cap.hidden)}
          </button>
        {/if}
        {#each visibleTail as line, index (index)}
          <div class="dokk-terminal-block__line">{@render ansiLine(line)}</div>
        {/each}
      </div>
    {/if}
  {/if}
</div>

<style>
  .dokk-terminal-block {
    --dokk-terminal-line-height: var(--dokk-component-terminalBlock-line-height);
    --dokk-terminal-font: var(--dokk-style-codeBlock);
    --dokk-terminal-gutter: var(--dokk-component-terminalBlock-gutter);
    --dokk-terminal-command-whitespace: pre;
    --dokk-terminal-line-whitespace: pre;
    --dokk-terminal-output-max-height: none;

    position: relative;
    margin: var(--dokk-component-terminalBlock-margin-y) 0;
    padding-left: var(--dokk-terminal-gutter);
    color: var(--dokk-semantic-onCodeSurface);
    background: var(--dokk-semantic-codeSurface);
    border-radius: var(--dokk-radius-xl);
    overflow: hidden;
  }

  .dokk-terminal-block[data-variant='tool'] {
    --dokk-terminal-line-height: var(--dokk-component-terminalCard-line-height);
    --dokk-terminal-font: var(--dokk-style-codeBlockSmall);
    --dokk-terminal-command-whitespace: pre-wrap;
    --dokk-terminal-line-whitespace: pre-wrap;
    --dokk-terminal-output-max-height: var(
      --dokk-component-terminalCard-output-max-height
    );
    margin: var(--dokk-component-terminalCard-margin) 0
      var(--dokk-component-terminalCard-margin)
      var(--dokk-component-terminalCard-margin);
    border: var(--dokk-hairline-width) solid
      color-mix(in srgb, var(--dokk-semantic-onSurface) 6%, transparent);
  }

  .dokk-terminal-block__banner {
    display: flex;
    align-items: flex-start;
    gap: var(--dokk-component-terminalBlock-banner-gap);
    margin-left: calc(-1 * var(--dokk-terminal-gutter));
    padding: var(--dokk-component-terminalBlock-banner-pad-y)
      var(--dokk-component-terminalBlock-banner-pad-x)
      var(--dokk-component-terminalBlock-banner-pad-y) var(--dokk-terminal-gutter);
    border-top-left-radius: var(--dokk-radius-xl);
    border-top-right-radius: var(--dokk-radius-xl);
    max-height: var(--dokk-component-terminalBlock-banner-max-height);
    overflow-y: auto;
  }

  .dokk-terminal-block__banner::-webkit-scrollbar-thumb {
    border: var(--dokk-component-terminalBlock-scrollbar-thumb-inset) solid
      transparent;
    background-clip: padding-box;
    border-radius: var(--dokk-radius-md);
  }

  .dokk-terminal-block__banner::-webkit-scrollbar-track {
    margin: var(--dokk-component-terminalBlock-scrollbar-track-margin);
  }

  .dokk-terminal-block[data-body] .dokk-terminal-block__banner {
    border-bottom: var(--dokk-hairline-width) solid
      var(--dokk-semantic-surfaceContainerHigh);
  }

  .dokk-terminal-block__prompt {
    display: flex;
    flex-direction: column;
    min-width: 0;
    flex: 1;
    font: var(--dokk-terminal-font);
  }

  .dokk-terminal-block__prompt-line {
    position: relative;
    display: flex;
    align-items: baseline;
    gap: var(--dokk-component-terminalBlock-prompt-gap);
    min-width: 0;
    line-height: var(--dokk-terminal-line-height);
  }

  .dokk-terminal-block__run-state {
    position: absolute;
    left: calc(
      -1 * var(--dokk-terminal-gutter) + var(--dokk-component-terminalBlock-dot-inset)
    );
    top: calc(var(--dokk-terminal-line-height) / 2);
    transform: translateY(-50%);
  }

  .dokk-terminal-block__state-label {
    position: absolute;
    width: var(--dokk-borderWidth-thin);
    height: var(--dokk-borderWidth-thin);
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
    user-select: none;
  }

  .dokk-terminal-block__cwd {
    flex: none;
    color: var(--dokk-semantic-onSurfaceTertiary);
    user-select: none;
  }

  .dokk-terminal-block__command {
    display: block;
    min-width: 0;
    overflow-x: auto;
    white-space: var(--dokk-terminal-command-whitespace);
    overflow-wrap: anywhere;
    color: var(--dokk-semantic-onCodeSurface);
  }

  .dokk-terminal-block__command:focus-visible {
    outline: var(--dokk-borderWidth-focusRing) solid var(--dokk-semantic-focusRing);
    outline-offset: calc(-1 * var(--dokk-borderWidth-focusRing));
  }

  .dokk-terminal-block__status {
    flex: none;
    position: sticky;
    top: 0;
    --dokk-pill-height: var(--dokk-terminal-line-height);
    --dokk-pill-color: var(--dokk-semantic-statusDangerPrimary);
    user-select: none;
  }

  .dokk-terminal-block__copy {
    flex: none;
    position: sticky;
    top: 0;
    background-color: var(--dokk-semantic-codeSurface);
    border: none;
    padding: 0;
    margin: 0;
    color: var(--dokk-semantic-onSurfaceSecondary);
    cursor: pointer;
    font: var(--dokk-style-subhead);
    line-height: var(--dokk-terminal-line-height);
    user-select: none;
  }

  .dokk-terminal-block__output {
    max-height: var(--dokk-terminal-output-max-height);
    padding: var(--dokk-component-terminalBlock-output-pad-y)
      var(--dokk-component-terminalBlock-output-pad-x)
      var(--dokk-component-terminalBlock-output-pad-y) 0;
    font: var(--dokk-terminal-font);
    overflow-x: auto;
    overflow-y: auto;
  }

  .dokk-terminal-block__output::-webkit-scrollbar-thumb {
    border: var(--dokk-component-terminalBlock-scrollbar-thumb-inset) solid
      transparent;
    background-clip: padding-box;
    border-radius: var(--dokk-radius-md);
  }

  .dokk-terminal-block__output::-webkit-scrollbar-track {
    margin: var(--dokk-component-terminalBlock-scrollbar-track-margin);
  }

  .dokk-terminal-block__line {
    min-height: var(--dokk-terminal-line-height);
    white-space: var(--dokk-terminal-line-whitespace);
    overflow-wrap: anywhere;
  }

  .dokk-terminal-block__expand {
    display: block;
    width: 100%;
    padding: 0;
    border: none;
    background-color: transparent;
    color: var(--dokk-semantic-onSurfaceTertiary);
    cursor: pointer;
    font: inherit;
    text-align: left;
    user-select: none;
  }

  @media (hover: hover) {
    .dokk-terminal-block__expand:hover {
      color: var(--dokk-semantic-onSurfaceSecondary);
    }
  }

  .dokk-terminal-block__empty {
    padding: var(--dokk-component-terminalBlock-output-pad-y)
      var(--dokk-component-terminalBlock-output-pad-x)
      var(--dokk-component-terminalBlock-output-pad-y) 0;
    font: var(--dokk-terminal-font);
    color: var(--dokk-semantic-onSurfaceTertiary);
  }
</style>
