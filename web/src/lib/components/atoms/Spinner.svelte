<script lang="ts">
  let { size = 'md' }: {
    size?: 'sm' | 'md' | 'lg';
  } = $props();
</script>

<span
  class="dokk-spinner"
  data-size={size}
  role="status"
  aria-label="Loading"
>
  <span class="dokk-spinner__track"></span>
  <span class="dokk-spinner__rotor">
    <span class="dokk-spinner__clip" data-side="left">
      <span class="dokk-spinner__arc"></span>
    </span>
    <span class="dokk-spinner__clip" data-side="right">
      <span class="dokk-spinner__arc"></span>
    </span>
  </span>
</span>

<style>
  .dokk-spinner {
    position: relative;
    display: inline-block;
    flex-shrink: 0;
    color: var(--dokk-semantic-onSurfaceTertiary);
  }

  .dokk-spinner[data-size='sm'] {
    --dokk-spinner-edge: var(--dokk-component-stateDot-spinner);
    width: var(--dokk-spinner-edge);
    height: var(--dokk-spinner-edge);
  }
  .dokk-spinner[data-size='md'] {
    --dokk-spinner-edge: var(--dokk-iconSize-md);
    width: var(--dokk-spinner-edge);
    height: var(--dokk-spinner-edge);
  }
  .dokk-spinner[data-size='lg'] {
    --dokk-spinner-edge: var(--dokk-iconSize-lg);
    width: var(--dokk-spinner-edge);
    height: var(--dokk-spinner-edge);
  }

  .dokk-spinner__track,
  .dokk-spinner__arc {
    position: absolute;
    box-sizing: border-box;
    border: calc(var(--dokk-spinner-edge) / 12) solid currentColor;
    border-radius: var(--dokk-radius-pill);
    corner-shape: var(--dokk-cornerShape-round);
  }

  .dokk-spinner__track {
    inset: calc(var(--dokk-spinner-edge) / 16);
    opacity: 0.25;
  }

  .dokk-spinner__rotor {
    position: absolute;
    inset: 0;
    animation: dokk-spin 1.5s linear infinite;
  }

  .dokk-spinner__clip {
    position: absolute;
    top: 0;
    width: 50%;
    height: 100%;
    overflow: hidden;
  }

  .dokk-spinner__clip[data-side='left'] {
    left: 0;
  }
  .dokk-spinner__clip[data-side='right'] {
    right: 0;
  }

  .dokk-spinner__arc {
    top: calc(var(--dokk-spinner-edge) / 16);
    width: calc(var(--dokk-spinner-edge) - 2 * (var(--dokk-spinner-edge) / 16));
    height: calc(
      var(--dokk-spinner-edge) - 2 * (var(--dokk-spinner-edge) / 16)
    );
  }

  .dokk-spinner__clip[data-side='left'] .dokk-spinner__arc {
    left: calc(var(--dokk-spinner-edge) / 16);
    border-color: currentColor transparent transparent currentColor;
    transform: rotate(81deg);
    animation: dokk-spin-breathe-left 1.5s ease-in-out infinite;
  }

  .dokk-spinner__clip[data-side='right'] .dokk-spinner__arc {
    right: calc(var(--dokk-spinner-edge) / 16);
    border-color: currentColor currentColor transparent transparent;
    transform: rotate(-81deg);
    animation: dokk-spin-breathe-right 1.5s ease-in-out infinite;
  }

  @keyframes dokk-spin {
    to {
      transform: rotate(360deg);
    }
  }

  @keyframes dokk-spin-breathe-left {
    0%,
    100% {
      transform: rotate(99deg);
    }
    50% {
      transform: rotate(62.5deg);
    }
  }

  @keyframes dokk-spin-breathe-right {
    0%,
    100% {
      transform: rotate(-99deg);
    }
    50% {
      transform: rotate(-62.5deg);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .dokk-spinner__rotor,
    .dokk-spinner__clip[data-side='left'] .dokk-spinner__arc,
    .dokk-spinner__clip[data-side='right'] .dokk-spinner__arc {
      animation: none;
    }
  }
</style>
