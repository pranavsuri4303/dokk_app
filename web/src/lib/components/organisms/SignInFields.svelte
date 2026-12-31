<script lang="ts">
  import Button from '../atoms/Button.svelte';
  import Input from '../atoms/Input.svelte';

  let {
    mode = 'signIn',
    email = $bindable(''),
    name = $bindable(''),
    password = $bindable(''),
    emailError = null,
    nameError = null,
    passwordError = null,
    pending = false,
    submitLabel = 'Sign in',
    onemailinput,
    onemailblur,
    onnameinput,
    onnameblur,
    onpasswordinput,
    onpasswordblur,
    onsubmit,
  }: {
    mode?: 'signIn' | 'signUp';
    email?: string;
    name?: string;
    password?: string;
    emailError?: string | null;
    nameError?: string | null;
    passwordError?: string | null;
    pending?: boolean;
    submitLabel?: string;
    onemailinput?: (event: Event) => void;
    onemailblur?: () => void;
    onnameinput?: (event: Event) => void;
    onnameblur?: () => void;
    onpasswordinput?: (event: Event) => void;
    onpasswordblur?: () => void;
    onsubmit?: (event: SubmitEvent) => void;
  } = $props();

  const passwordDescription = $derived(
    passwordError
      ? 'dokk-auth-password-error'
      : mode === 'signUp'
        ? 'dokk-auth-password-hint'
        : undefined,
  );
</script>

<form class="dokk-signin-fields" novalidate {onsubmit}>
  <div class="dokk-signin-fields__field">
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
      oninput={onemailinput}
      onblur={onemailblur}
    />
    {#if emailError}
      <p
        id="dokk-auth-email-error"
        class="dokk-signin-fields__error"
        role="alert"
      >
        {emailError}
      </p>
    {/if}
  </div>

  {#if mode === 'signUp'}
    <div class="dokk-signin-fields__field">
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
        oninput={onnameinput}
        onblur={onnameblur}
      />
      {#if nameError}
        <p
          id="dokk-auth-name-error"
          class="dokk-signin-fields__error"
          role="alert"
        >
          {nameError}
        </p>
      {/if}
    </div>
  {/if}

  <div class="dokk-signin-fields__field">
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
      autocomplete={mode === 'signIn' ? 'current-password' : 'new-password'}
      disabled={pending}
      invalid={passwordError !== null}
      describedBy={passwordDescription}
      oninput={onpasswordinput}
      onblur={onpasswordblur}
    />
    {#if mode === 'signUp'}
      <p id="dokk-auth-password-hint" class="dokk-signin-fields__hint">
        Use at least 8 characters.
      </p>
    {/if}
    {#if passwordError}
      <p
        id="dokk-auth-password-error"
        class="dokk-signin-fields__error"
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

<style>
  .dokk-signin-fields {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-md);
    width: 100%;
    text-align: left;
  }

  .dokk-signin-fields__field {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-xs);
    width: 100%;
  }

  .dokk-signin-fields__error {
    margin: 0;
    font: var(--dokk-style-body);
    color: var(--dokk-semantic-onSurface);
  }

  .dokk-signin-fields__hint {
    margin: 0;
    font: var(--dokk-style-caption);
    color: var(--dokk-semantic-onSurfaceMuted);
  }
</style>
