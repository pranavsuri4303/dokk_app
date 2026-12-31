<script lang="ts">
  import Icon from './Icon.svelte';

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
    <Icon name="user" size="md" />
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
    corner-shape: var(--dokk-cornerShape-round);
    background: var(--dokk-semantic-surfaceContainerHigh);
    color: var(--dokk-semantic-onSurfaceSecondary);
    overflow: hidden;
    flex-shrink: 0;
  }

  .dokk-avatar[data-size='sm'] {
    width: var(--dokk-iconSize-lg);
    height: var(--dokk-iconSize-lg);
  }
  .dokk-avatar[data-size='md'] {
    width: var(--dokk-spacing-xxl);
    height: var(--dokk-spacing-xxl);
  }
  .dokk-avatar[data-size='lg'] {
    width: var(--dokk-spacing-nav);
    height: var(--dokk-spacing-nav);
  }
  .dokk-avatar[data-size='xl'] {
    width: var(--dokk-iconSize-display);
    height: var(--dokk-iconSize-display);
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

  .dokk-avatar__online {
    position: absolute;
    bottom: 0;
    right: 0;
    width: var(--dokk-component-stateDot-dot);
    height: var(--dokk-component-stateDot-dot);
    border-radius: var(--dokk-radius-pill);
    corner-shape: var(--dokk-cornerShape-round);
    background: var(--dokk-semantic-onStatusSuccess);
    border: var(--dokk-hairline-width) solid var(--dokk-semantic-surface);
  }
</style>
