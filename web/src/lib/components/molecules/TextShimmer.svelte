<script lang="ts">
  let {
    active = false,
    children
  }: {
    active?: boolean;
    children?: import('svelte').Snippet;
  } = $props();
</script>

<span class="dokk-text-shimmer" data-active={active || undefined}>
  <span class="dokk-text-shimmer__content">
    {@render children?.()}
  </span>
  {#if active}
    <span class="dokk-text-shimmer__decoration" aria-hidden="true" inert>
      <span class="dokk-text-shimmer__sweep">
        <span class="dokk-text-shimmer__content dokk-text-shimmer__highlight">
          {@render children?.()}
        </span>
      </span>
    </span>
  {/if}
</span>

<style>
  .dokk-text-shimmer {
    position: relative;
    display: inline-grid;
    width: max-content;
    max-width: 100%;
    min-width: 0;
    vertical-align: top;
    color: inherit;
  }

  .dokk-text-shimmer__content {
    display: flex;
    align-items: center;
    min-width: 0;
    color: inherit;
  }

  .dokk-text-shimmer__decoration {
    position: absolute;
    inset: 0;
    overflow: clip;
    pointer-events: none;
    user-select: none;
  }

  .dokk-text-shimmer__sweep {
    position: absolute;
    inset: 0;
    overflow: hidden;
    color: color-mix(
      in srgb,
      var(--dokk-semantic-onSurface) 45%,
      transparent
    );
    mask-image: linear-gradient(
      105deg,
      transparent 0%,
      black 40% 60%,
      transparent 100%
    );
    transform: translateX(-100%);
    animation-name: dokk-text-shimmer-sweep;
  }

  .dokk-text-shimmer__highlight {
    width: 100%;
    height: 100%;
    transform: translateX(100%);
    animation-name: dokk-text-shimmer-highlight;
  }

  .dokk-text-shimmer__sweep,
  .dokk-text-shimmer__highlight {
    animation-duration: calc(var(--dokk-motion-duration-medium) * 5);
    animation-delay: var(--dokk-motion-duration-medium);
    animation-timing-function: steps(48, end);
    animation-iteration-count: infinite;
  }

  @keyframes dokk-text-shimmer-sweep {
    0% {
      transform: translateX(-100%);
    }
    66.6667%,
    100% {
      transform: translateX(100%);
    }
  }

  @keyframes dokk-text-shimmer-highlight {
    0% {
      transform: translateX(100%);
    }
    66.6667%,
    100% {
      transform: translateX(-100%);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .dokk-text-shimmer__decoration {
      display: none;
    }

    .dokk-text-shimmer__sweep,
    .dokk-text-shimmer__highlight {
      animation: none;
    }
  }
</style>
