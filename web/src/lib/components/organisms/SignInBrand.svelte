<script lang="ts">
  import Icon from '../atoms/Icon.svelte';

  let {
    mode = 'signIn',
  }: {
    mode?: 'signIn' | 'signUp';
  } = $props();
</script>

<div class="dokk-signin-brand">
  <div class="dokk-signin-brand__badge" aria-hidden="true">
    <Icon name="chat" size="xl" />
  </div>
  <h1 id="dokk-signin-title" class="dokk-signin-brand__title">Dokk</h1>
  <p class="dokk-signin-brand__subtitle">
    {mode === 'signIn'
      ? 'Sign in to your Dokk server'
      : 'Create your Dokk account'}
  </p>
</div>

<style>
  .dokk-signin-brand {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--dokk-spacing-md);
  }

  .dokk-signin-brand__badge {
    display: flex;
    align-items: center;
    justify-content: center;
    width: var(--dokk-iconSize-display);
    height: var(--dokk-iconSize-display);
    color: var(--dokk-semantic-accent);
  }

  .dokk-signin-brand__title {
    margin: 0;
    font: var(--dokk-style-display);
    color: var(--dokk-semantic-onSurface);
  }

  .dokk-signin-brand__subtitle {
    margin: 0;
    font: var(--dokk-style-body);
    color: var(--dokk-semantic-onSurfaceSecondary);
  }
</style>
