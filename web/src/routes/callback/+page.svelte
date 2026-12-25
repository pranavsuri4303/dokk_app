<script lang="ts">
  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import Button from '$components/atoms/Button.svelte';
  import Card from '$components/atoms/Card.svelte';
  import Icon from '$components/atoms/Icon.svelte';
  import Spinner from '$components/atoms/Spinner.svelte';
  import { auth } from '$stores/auth.svelte';

  let phase = $state<'working' | 'error'>('working');
  let message = $state('Completing sign-in…');

  onMount(() => {
    void (async () => {
      const ok = await auth.completeSignIn(window.location.search);
      if (ok) {
        await goto('/', { replaceState: true });
        return;
      }
      phase = 'error';
      message = auth.error ?? 'Sign-in failed. Please try again.';
    })();
  });

  function handleBack() {
    void goto('/');
  }
</script>

<main class="dokk-callback" aria-labelledby="dokk-callback-title">
  <Card elevation={2}>
    <div class="dokk-callback__content">
      <h1 id="dokk-callback-title" class="dokk-callback__title">Dokk sign-in</h1>
      {#if phase === 'working'}
        <div class="dokk-callback__status" role="status">
          <Spinner size="md" />
          <span>{message}</span>
        </div>
      {:else}
        <div class="dokk-callback__error" role="alert">
          <Icon name="alert" size="md" />
          <span>{message}</span>
        </div>
        <Button variant="primary" onclick={handleBack}>Back to sign in</Button>
      {/if}
    </div>
  </Card>
</main>

<style>
  .dokk-callback {
    display: flex;
    align-items: center;
    justify-content: center;
    min-height: 100vh;
    padding: var(--dokk-spacing-xl);
    background: var(--dokk-semantic-background);
  }

  .dokk-callback :global(.dokk-card) {
    width: 100%;
    max-width: calc(var(--dokk-layout-signIn-fieldMaxWidth) + var(--dokk-spacing-xxl) * 2);
  }

  .dokk-callback__content {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--dokk-spacing-md);
    padding: var(--dokk-spacing-lg);
    text-align: center;
  }

  .dokk-callback__title {
    margin: 0;
    font: var(--dokk-style-title);
    color: var(--dokk-semantic-onSurface);
  }

  .dokk-callback__status {
    display: flex;
    align-items: center;
    gap: var(--dokk-spacing-sm);
    font: var(--dokk-style-body);
    color: var(--dokk-semantic-onSurfaceSecondary);
  }

  .dokk-callback__error {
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

  .dokk-callback__error :global(.dokk-icon) {
    color: var(--dokk-color-danger-400);
  }
</style>
