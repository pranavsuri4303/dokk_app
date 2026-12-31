<script lang="ts">
  import Badge from '../atoms/Badge.svelte';
  import Card from '../atoms/Card.svelte';
  import Icon from '../atoms/Icon.svelte';
  import SignInBrand from './SignInBrand.svelte';
  import SignInModeSwitch from './SignInModeSwitch.svelte';
  import SignInFields from './SignInFields.svelte';
  import {
    emailFieldError,
    signInPasswordError,
    signUpNameError,
    signUpPasswordError,
  } from '$lib/auth/validation';

  type AuthStatus = 'signedOut' | 'signingIn' | 'signedIn' | 'expired';

  let {
    status,
    error,
    onsignin,
    onsignup,
    onclearerror,
    providers,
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
        : 'Create account',
  );
</script>

<main class="dokk-signin" aria-labelledby="dokk-signin-title">
  <Card elevation={2}>
    <div class="dokk-signin__content">
      <SignInBrand {mode} />
      <SignInModeSwitch {mode} disabled={pending} onmodechange={setMode} />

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

      <SignInFields
        {mode}
        bind:email
        bind:name
        bind:password
        {emailError}
        {nameError}
        {passwordError}
        {pending}
        {submitLabel}
        onemailinput={handleEmailInput}
        onemailblur={handleEmailBlur}
        onnameinput={handleNameInput}
        onnameblur={handleNameBlur}
        onpasswordinput={handlePasswordInput}
        onpasswordblur={handlePasswordBlur}
        onsubmit={handleSubmit}
      />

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

  .dokk-signin__providers {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-sm);
    width: 100%;
  }
</style>
