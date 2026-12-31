<script lang="ts">
  import Button from '../atoms/Button.svelte';
  import Icon from '../atoms/Icon.svelte';

  export type SidebarTerminalFixture =
    | 'missing'
    | 'loading'
    | 'creating'
    | 'connecting'
    | 'disconnected'
    | 'readonly'
    | 'exited'
    | 'closed'
    | 'unavailable'
    | 'error';

  let {
    fixture = 'missing',
    screenText = '',
    errorMessage = '',
    exitCode = 0,
    onnew,
    onreconnect,
    onretry,
    oncontrol
  }: {
    fixture?: SidebarTerminalFixture;
    screenText?: string;
    errorMessage?: string;
    exitCode?: number | string;
    onnew?: () => void;
    onreconnect?: () => void;
    onretry?: () => void;
    oncontrol?: () => void;
  } = $props();

  const status = $derived.by(() => {
    if (fixture === 'loading') return 'Reading terminal environment…';
    if (fixture === 'creating') return 'Starting…';
    if (fixture === 'connecting') return 'Connecting…';
    if (fixture === 'disconnected') return 'Disconnected.';
    if (fixture === 'readonly') return 'This view is read-only.';
    if (fixture === 'exited') return `Process exited (${exitCode})`;
    if (fixture === 'closed') return 'Terminal closed.';
    if (fixture === 'unavailable') return 'Unavailable';
    return undefined;
  });
  const showStatus = $derived(
    fixture !== 'missing' &&
      (status !== undefined ||
        fixture === 'disconnected' ||
        fixture === 'readonly')
  );
  const showScreen = $derived(fixture !== 'missing');
  const showError = $derived(fixture === 'error' && errorMessage !== '');
  const ended = $derived(fixture === 'exited' || fixture === 'closed');
</script>

<section
  class="dokk-sidebar-terminal"
  data-sidebar-terminal=""
  data-fixture={fixture}
>
  {#if fixture === 'missing'}
    <div class="dokk-sidebar-terminal__empty">
      <span class="dokk-sidebar-terminal__empty-icon">
        <Icon name="terminal" size="xl" />
      </span>
      <p class="dokk-sidebar-terminal__empty-message" role="alert">
        This terminal no longer exists. Open a new terminal.
      </p>
      <Button variant="primary" size="md" onclick={onnew}>New terminal</Button>
    </div>
  {:else}
    {#if showStatus}
      <div class="dokk-sidebar-terminal__status" role="status">
        {#if status !== undefined}
          <span>{status}</span>
        {/if}
        {#if fixture === 'readonly'}
          <Button variant="secondary" size="sm" onclick={oncontrol}
            >Take control</Button
          >
        {/if}
        {#if fixture === 'disconnected'}
          <Button variant="secondary" size="sm" onclick={onreconnect}
            >Reconnect</Button
          >
        {/if}
        {#if ended}
          <Button variant="primary" size="sm" onclick={onnew}>New terminal</Button>
        {/if}
      </div>
    {/if}
    {#if showScreen}
      <div class="dokk-sidebar-terminal__screen">
        {#if screenText !== ''}
          <pre class="dokk-sidebar-terminal__fixture">{screenText}</pre>
        {/if}
      </div>
    {/if}
    {#if showError}
      <p class="dokk-sidebar-terminal__error" role="alert">
        Terminal error: {errorMessage}
      </p>
    {/if}
  {/if}
</section>

<style>
  .dokk-sidebar-terminal {
    display: flex;
    flex: 1;
    flex-direction: column;
    box-sizing: border-box;
    height: 100%;
    min-height: 0;
    padding-top: var(--dokk-component-sidebarTerminal-pad-top);
    color: var(--dokk-semantic-onSurface);
    font-size: var(--dokk-component-sidebarTerminal-chrome-font);
  }

  .dokk-sidebar-terminal__screen {
    flex: 1;
    min-height: 0;
    min-width: 0;
    overflow: hidden;
    padding: var(--dokk-component-sidebarTerminal-screen-pad);
    color: var(--dokk-semantic-onSurface);
    background: var(--dokk-semantic-background);
    isolation: isolate;
  }

  .dokk-sidebar-terminal__fixture {
    margin: 0;
    height: 100%;
    overflow: auto;
    font-family: var(--dokk-font-family-mono);
    font-size: var(--dokk-font-size-terminal);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .dokk-sidebar-terminal__status {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--dokk-component-sidebarTerminal-status-gap);
    padding: calc(var(--dokk-component-sidebarTerminal-pad-top) * 5 / 8)
      var(--dokk-spacing-md);
    background: var(--dokk-semantic-surfaceRaised);
  }

  .dokk-sidebar-terminal__error {
    margin: 0;
    padding: var(--dokk-spacing-snug) var(--dokk-spacing-md);
    overflow-wrap: anywhere;
    color: var(--dokk-semantic-onSurface);
    background: var(--dokk-semantic-surfaceRaised);
  }

  .dokk-sidebar-terminal__empty {
    display: flex;
    flex: 1;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--dokk-component-sidebarTerminal-empty-gap);
    min-height: 0;
    padding: var(--dokk-component-sidebarTerminal-empty-pad);
    overflow: auto;
    text-align: center;
  }

  .dokk-sidebar-terminal__empty-icon {
    display: flex;
    align-items: center;
    justify-content: center;
    width: var(--dokk-controlSize-md-height);
    height: var(--dokk-controlSize-md-height);
    color: var(--dokk-semantic-onSurface);
  }

  .dokk-sidebar-terminal__empty-message {
    max-width: var(--dokk-component-sidebarTerminal-empty-max);
    margin: 0;
    line-height: var(--dokk-lineHeight-bodyRelaxed);
    overflow-wrap: anywhere;
  }
</style>
