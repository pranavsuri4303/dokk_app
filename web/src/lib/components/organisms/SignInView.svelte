<script lang="ts">
  import Badge from '../atoms/Badge.svelte';
  import Button from '../atoms/Button.svelte';
  import Card from '../atoms/Card.svelte';
  import Icon from '../atoms/Icon.svelte';
  import Spinner from '../atoms/Spinner.svelte';
  import type { AuthStatus } from '$stores/auth.svelte';

  let {
    status,
    error,
    onsignin
  }: {
    status: AuthStatus;
    error: string | null;
    onsignin: () => void;
  } = $props();
</script>

<main class="dokk-signin" aria-labelledby="dokk-signin-title">
  <Card elevation={2}>
    <div class="dokk-signin__content">
      <div class="dokk-signin__badge" aria-hidden="true">
        <Icon name="chat" size="xl" />
      </div>
      <h1 id="dokk-signin-title" class="dokk-signin__title">Dokk</h1>
      <p class="dokk-signin__subtitle">Sign in to your Dokk server</p>

      {#if status === 'signingIn'}
        <div class="dokk-signin__status" role="status">
          <Spinner size="md" />
          <span>Opening browser approval…</span>
        </div>
      {:else}
        {#if status === 'expired'}
          <div class="dokk-signin__notice" role="status">
            <Badge variant="warning">Session expired</Badge>
            <span>Please sign in again.</span>
          </div>
        {/if}
        {#if error}
          <div class="dokk-signin__error" role="alert">
            <Icon name="alert" size="md" />
            <span>{error}</span>
          </div>
        {/if}
        <Button variant="primary" size="lg" onclick={onsignin}>
          <Icon name="user" size="sm" />
          Sign in with browser
        </Button>
        <p class="dokk-signin__hint">
          You will approve access in your browser. Dokk never sees your password.
        </p>
        <p class="dokk-signin__footnote">
          Requires this page to be served at http://127.0.0.1:&lt;port&gt;.
        </p>
      {/if}
    </div>
  </Card>
</main>

<style>
  .dokk-signin {
    display: flex;
    align-items: center;
    justify-content: center;
    min-height: 100vh;
    padding: var(--dokk-spacing-xl);
    background: var(--dokk-semantic-background);
  }

  .dokk-signin :global(.dokk-card) {
    width: 100%;
    max-width: calc(var(--dokk-layout-signIn-fieldMaxWidth) + var(--dokk-spacing-xxl) * 2);
  }

  .dokk-signin__content {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--dokk-spacing-md);
    padding: var(--dokk-spacing-lg);
    text-align: center;
  }

  .dokk-signin__badge {
    display: flex;
    align-items: center;
    justify-content: center;
    width: var(--dokk-iconSize-display);
    height: var(--dokk-iconSize-display);
    color: var(--dokk-semantic-accent);
  }

  .dokk-signin__title {
    margin: 0;
    font: var(--dokk-style-display);
    color: var(--dokk-semantic-onSurface);
  }

  .dokk-signin__subtitle {
    margin: 0;
    font: var(--dokk-style-body);
    color: var(--dokk-semantic-onSurfaceSecondary);
  }

  .dokk-signin__status {
    display: flex;
    align-items: center;
    gap: var(--dokk-spacing-sm);
    font: var(--dokk-style-body);
    color: var(--dokk-semantic-onSurfaceSecondary);
  }

  .dokk-signin__notice {
    display: flex;
    align-items: center;
    gap: var(--dokk-spacing-sm);
    font: var(--dokk-style-body);
    color: var(--dokk-semantic-onSurface);
  }

  .dokk-signin__error {
    display: flex;
    align-items: flex-start;
    gap: var(--dokk-spacing-sm);
    width: 100%;
    padding: var(--dokk-spacing-md);
    border-radius: var(--dokk-radius-md);
    background: var(--dokk-semantic-surfaceContainerHigh);
    color: var(--dokk-semantic-onSurface);
    font: var(--dokk-style-body);
    text-align: left;
  }

  .dokk-signin__error :global(.dokk-icon) {
    color: var(--dokk-color-danger-400);
  }

  .dokk-signin__hint {
    margin: 0;
    font: var(--dokk-style-body);
    color: var(--dokk-semantic-onSurfaceSecondary);
    max-width: var(--dokk-layout-signIn-fieldMaxWidth);
  }

  .dokk-signin__footnote {
    margin: 0;
    font: var(--dokk-style-caption);
    color: var(--dokk-semantic-onSurfaceMuted);
  }
</style>
