<script lang="ts">
  import Badge from '../atoms/Badge.svelte';
  import Button from '../atoms/Button.svelte';
  import Card from '../atoms/Card.svelte';
  import Icon from '../atoms/Icon.svelte';
  import Input from '../atoms/Input.svelte';
  import {
    emailFieldError,
    signInPasswordError,
    signUpNameError,
    signUpPasswordError
  } from '$lib/auth/validation';
  import type { AuthStatus } from '$stores/auth.svelte';

  let {
    status,
    error,
    onsignin,
    onsignup,
    onclearerror,
    providers
  }: {
    status: AuthStatus;
    error: string | null;
    onsignin: (email: string, password: string) => Promise<void>;
    onsignup: (email: string, name: string, password: string) => Promise<void>;
    onclearerror: () => void;
    providers?: import('svelte').Snippet;
  } = $props();

  let mode = $state<'signIn' | 'signUp'>('signIn');
  let email = $state('');
  let name = $state('');
  let password = $state('');
  let emailError = $state<string | null>(null);
  let nameError = $state<string | null>(null);
  let passwordError = $state<string | null>(null);
  let attempted = $state(false);

  const pending = $derived(status === 'signingIn');

  function passwordFieldError(value: string): string | null {
    return mode === 'signIn'
      ? signInPasswordError(value)
      : signUpPasswordError(value);
  }

  function clearServerError(): void {
    if (error) onclearerror();
  }

  function setMode(next: 'signIn' | 'signUp'): void {
    if (pending || next === mode) return;
    mode = next;
    attempted = false;
    emailError = null;
    nameError = null;
    passwordError = null;
    clearServerError();
  }

  function eventValue(event: Event): string {
    return (event.currentTarget as HTMLInputElement).value;
  }

  function handleEmailInput(event: Event): void {
    clearServerError();
    if (attempted || emailError)
      emailError = emailFieldError(eventValue(event));
  }

  function handleEmailBlur(): void {
    if (email.trim() || attempted) emailError = emailFieldError(email);
  }

  function handleNameInput(event: Event): void {
    clearServerError();
    if (attempted || nameError) nameError = signUpNameError(eventValue(event));
  }

  function handleNameBlur(): void {
    if (name.trim() || attempted) nameError = signUpNameError(name);
  }

  function handlePasswordInput(event: Event): void {
    clearServerError();
    if (attempted || passwordError)
      passwordError = passwordFieldError(eventValue(event));
  }

  function handlePasswordBlur(): void {
    if (password || attempted) passwordError = passwordFieldError(password);
  }

  async function handleSubmit(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (pending) return;
    attempted = true;
    clearServerError();
    emailError = emailFieldError(email);
    nameError = mode === 'signUp' ? signUpNameError(name) : null;
    passwordError = passwordFieldError(password);
    if (emailError || nameError || passwordError) return;
    const trimmedEmail = email.trim();
    if (mode === 'signIn') {
      await onsignin(trimmedEmail, password);
    } else {
      await onsignup(trimmedEmail, name.trim(), password);
    }
  }

  const submitLabel = $derived(
    pending
      ? mode === 'signIn'
        ? 'Signing in…'
        : 'Creating account…'
      : mode === 'signIn'
        ? 'Sign in'
        : 'Create account'
  );

  const passwordDescription = $derived(
    passwordError
      ? 'dokk-auth-password-error'
      : mode === 'signUp'
        ? 'dokk-auth-password-hint'
        : undefined
  );
</script>

<main class="dokk-signin" aria-labelledby="dokk-signin-title">
  <Card elevation={2}>
    <div class="dokk-signin__content">
      <div class="dokk-signin__badge" aria-hidden="true">
        <Icon name="chat" size="xl" />
      </div>
      <h1 id="dokk-signin-title" class="dokk-signin__title">Dokk</h1>
      <p class="dokk-signin__subtitle">
        {mode === 'signIn'
          ? 'Sign in to your Dokk server'
          : 'Create your Dokk account'}
      </p>

      <div
        class="dokk-signin__modes"
        role="group"
        aria-label="Authentication mode"
      >
        <button
          type="button"
          class="dokk-signin__mode"
          aria-pressed={mode === 'signIn'}
          disabled={pending}
          onclick={() => setMode('signIn')}
        >
          Sign in
        </button>
        <button
          type="button"
          class="dokk-signin__mode"
          aria-pressed={mode === 'signUp'}
          disabled={pending}
          onclick={() => setMode('signUp')}
        >
          Sign up
        </button>
      </div>

      {#if status === 'expired'}
        <div class="dokk-signin__notice" role="status">
          <Badge variant="warning">Session expired</Badge>
          <span>{error ?? 'Please sign in again.'}</span>
        </div>
      {/if}
      {#if error && status !== 'expired'}
        <div class="dokk-signin__error" role="alert">
          <Icon name="alert" size="md" />
          <span>{error}</span>
        </div>
      {/if}

      <form class="dokk-signin__form" novalidate onsubmit={handleSubmit}>
        <div class="dokk-signin__field">
          <Input
            id="dokk-auth-email"
            name="email"
            type="email"
            size="md"
            label="Email"
            bind:value={email}
            placeholder="you@example.com"
            autocomplete="email"
            disabled={pending}
            invalid={emailError !== null}
            describedBy={emailError ? 'dokk-auth-email-error' : undefined}
            oninput={handleEmailInput}
            onblur={handleEmailBlur}
          />
          {#if emailError}
            <p
              id="dokk-auth-email-error"
              class="dokk-signin__fieldError"
              role="alert"
            >
              {emailError}
            </p>
          {/if}
        </div>

        {#if mode === 'signUp'}
          <div class="dokk-signin__field">
            <Input
              id="dokk-auth-name"
              name="name"
              type="text"
              size="md"
              label="Name"
              bind:value={name}
              placeholder="Your name"
              autocomplete="name"
              disabled={pending}
              invalid={nameError !== null}
              describedBy={nameError ? 'dokk-auth-name-error' : undefined}
              oninput={handleNameInput}
              onblur={handleNameBlur}
            />
            {#if nameError}
              <p
                id="dokk-auth-name-error"
                class="dokk-signin__fieldError"
                role="alert"
              >
                {nameError}
              </p>
            {/if}
          </div>
        {/if}

        <div class="dokk-signin__field">
          <Input
            id="dokk-auth-password"
            name="password"
            type="password"
            size="md"
            label="Password"
            bind:value={password}
            placeholder={mode === 'signIn'
              ? 'Your password'
              : 'At least 8 characters'}
            autocomplete={mode === 'signIn'
              ? 'current-password'
              : 'new-password'}
            disabled={pending}
            invalid={passwordError !== null}
            describedBy={passwordDescription}
            oninput={handlePasswordInput}
            onblur={handlePasswordBlur}
          />
          {#if mode === 'signUp'}
            <p id="dokk-auth-password-hint" class="dokk-signin__hint">
              Use at least 8 characters.
            </p>
          {/if}
          {#if passwordError}
            <p
              id="dokk-auth-password-error"
              class="dokk-signin__fieldError"
              role="alert"
            >
              {passwordError}
            </p>
          {/if}
        </div>

        <Button
          type="submit"
          variant="primary"
          size="md"
          fullWidth
          loading={pending}
          disabled={pending}
        >
          {submitLabel}
        </Button>
      </form>

      {#if providers}
        <div class="dokk-signin__providers">
          {@render providers()}
        </div>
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
    max-width: calc(
      var(--dokk-layout-signIn-fieldMaxWidth) + var(--dokk-spacing-xxl) * 2
    );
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

  .dokk-signin__modes {
    display: flex;
    gap: var(--dokk-spacing-xs);
    width: 100%;
    padding: var(--dokk-spacing-xs);
    border-radius: var(--dokk-radius-md);
    background: var(--dokk-semantic-surfaceContainerHigh);
  }

  .dokk-signin__mode {
    flex: 1;
    height: var(--dokk-controlSize-md-height);
    border: none;
    border-radius: var(--dokk-radius-sm);
    background: transparent;
    color: var(--dokk-semantic-onSurfaceSecondary);
    font: var(--dokk-style-bodyStrong);
    cursor: pointer;
  }

  .dokk-signin__mode[aria-pressed='true'] {
    background: var(--dokk-comp-button-primary-bg);
    color: var(--dokk-comp-button-primary-fg);
  }

  .dokk-signin__mode:disabled {
    cursor: not-allowed;
    opacity: var(--dokk-opacity-disabled);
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

  .dokk-signin__form {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-md);
    width: 100%;
    text-align: left;
  }

  .dokk-signin__field {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-xs);
    width: 100%;
  }

  .dokk-signin__fieldError {
    margin: 0;
    font: var(--dokk-style-body);
    color: var(--dokk-semantic-onSurface);
  }

  .dokk-signin__hint {
    margin: 0;
    font: var(--dokk-style-caption);
    color: var(--dokk-semantic-onSurfaceMuted);
  }

  .dokk-signin__providers {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-sm);
    width: 100%;
  }
</style>
