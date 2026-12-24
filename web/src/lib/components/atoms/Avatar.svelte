<script lang="ts">
  let {
    src = '',
    alt = '',
    initials = '',
    size = 'md',
    online = false
  }: {
    src?: string;
    alt?: string;
    initials?: string;
    size?: 'sm' | 'md' | 'lg' | 'xl';
    online?: boolean;
  } = $props();
</script>

<div class="dokk-avatar" data-size={size}>
  {#if src}
    <img class="dokk-avatar__img" {src} {alt} />
  {:else if initials}
    <span class="dokk-avatar__initials">{initials}</span>
  {:else}
    <svg class="dokk-avatar__fallback" viewBox="0 0 24 24" fill="none" aria-hidden="true">
      <path d="M12 12c2.21 0 4-1.79 4-4s-1.79-4-4-4-4 1.79-4 4 1.79 4 4 4z" fill="currentColor" opacity="0.5" />
      <path d="M12 14c-3.33 0-6 2.24-6 5v1h12v-1c0-2.76-2.67-5-6-5z" fill="currentColor" />
    </svg>
  {/if}
  {#if online}
    <span class="dokk-avatar__online"></span>
  {/if}
</div>

<style>
  .dokk-avatar {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border-radius: var(--dokk-radius-pill);
    background: var(--dokk-semantic-surfaceContainerHigh);
    color: var(--dokk-semantic-onSurfaceSecondary);
    overflow: hidden;
    flex-shrink: 0;
  }

  .dokk-avatar[data-size='sm'] {
    width: 24px;
    height: 24px;
  }
  .dokk-avatar[data-size='md'] {
    width: 32px;
    height: 32px;
  }
  .dokk-avatar[data-size='lg'] {
    width: 40px;
    height: 40px;
  }
  .dokk-avatar[data-size='xl'] {
    width: 48px;
    height: 48px;
  }

  .dokk-avatar__img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .dokk-avatar__initials {
    font: var(--dokk-style-bodyStrong);
    text-transform: uppercase;
  }

  .dokk-avatar__fallback {
    width: 60%;
    height: 60%;
  }

  .dokk-avatar__online {
    position: absolute;
    bottom: 0;
    right: 0;
    width: 10px;
    height: 10px;
    border-radius: var(--dokk-radius-pill);
    background: var(--dokk-color-success-400);
    border: 2px solid var(--dokk-semantic-surface);
  }
</style>