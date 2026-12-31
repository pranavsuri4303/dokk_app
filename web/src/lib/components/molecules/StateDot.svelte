<script lang="ts">
  export type StateDotState = 'done' | 'warning' | 'ongoing' | 'error' | 'idle';

  let {
    state,
    size
  }: {
    state: StateDotState;
    size?: number;
  } = $props();
</script>

{#if state === 'ongoing'}
  <span
    class="dokk-state-dot dokk-state-dot--spinner"
    data-state="ongoing"
    style:--dokk-state-dot-edge={size !== undefined
      ? `${size}px`
      : 'var(--dokk-component-stateDot-spinner)'}
    aria-hidden="true"
  >
    <span class="dokk-state-dot__track"></span>
    <span class="dokk-state-dot__rotor">
      <span class="dokk-state-dot__clip" data-side="left">
        <span class="dokk-state-dot__arc"></span>
      </span>
      <span class="dokk-state-dot__clip" data-side="right">
        <span class="dokk-state-dot__arc"></span>
      </span>
    </span>
  </span>
{:else}
  <span
    class="dokk-state-dot dokk-state-dot--solid"
    data-state={state}
    style:--dokk-state-dot-edge={size !== undefined
      ? `${size}px`
      : 'var(--dokk-component-stateDot-dot)'}
    aria-hidden="true"
  ></span>
{/if}

<style>
  .dokk-state-dot {
    position: relative;
    display: inline-block;
    flex: none;
    width: var(--dokk-state-dot-edge);
    height: var(--dokk-state-dot-edge);
  }

  .dokk-state-dot--solid::after {
    content: '';
    position: absolute;
    inset: 20%;
    border-radius: var(--dokk-radius-pill);
    corner-shape: var(--dokk-cornerShape-round);
    background: currentColor;
  }

  .dokk-state-dot--solid[data-state='done'] {
    color: var(--dokk-semantic-statusSuccessPrimary);
  }
  .dokk-state-dot--solid[data-state='warning'] {
    color: var(--dokk-semantic-statusWarnPrimary);
  }
  .dokk-state-dot--solid[data-state='error'] {
    color: var(--dokk-semantic-statusDangerPrimary);
  }
  .dokk-state-dot--solid[data-state='idle'] {
    color: var(--dokk-semantic-onSurfaceTertiary);
  }

  .dokk-state-dot--spinner {
    color: var(--dokk-semantic-onSurfaceTertiary);
  }

  .dokk-state-dot__track,
  .dokk-state-dot__arc {
    position: absolute;
    box-sizing: border-box;
    border: calc(var(--dokk-state-dot-edge) / 12) solid currentColor;
    border-radius: var(--dokk-radius-pill);
    corner-shape: var(--dokk-cornerShape-round);
  }

  .dokk-state-dot__track {
    inset: calc(var(--dokk-state-dot-edge) / 16);
    opacity: 0.25;
  }

  .dokk-state-dot__rotor {
    position: absolute;
    inset: 0;
    animation: dokk-state-dot-rotate 1.5s linear infinite;
  }

  .dokk-state-dot__clip {
    position: absolute;
    top: 0;
    width: 50%;
    height: 100%;
    overflow: hidden;
  }

  .dokk-state-dot__clip[data-side='left'] {
    left: 0;
  }
  .dokk-state-dot__clip[data-side='right'] {
    right: 0;
  }

  .dokk-state-dot__arc {
    top: calc(var(--dokk-state-dot-edge) / 16);
    width: calc(
      var(--dokk-state-dot-edge) - 2 * (var(--dokk-state-dot-edge) / 16)
    );
    height: calc(
      var(--dokk-state-dot-edge) - 2 * (var(--dokk-state-dot-edge) / 16)
    );
  }

  .dokk-state-dot__clip[data-side='left'] .dokk-state-dot__arc {
    left: calc(var(--dokk-state-dot-edge) / 16);
    border-color: currentColor transparent transparent currentColor;
    transform: rotate(81deg);
    animation: dokk-state-dot-breathe-left 1.5s ease-in-out infinite;
  }

  .dokk-state-dot__clip[data-side='right'] .dokk-state-dot__arc {
    right: calc(var(--dokk-state-dot-edge) / 16);
    border-color: currentColor currentColor transparent transparent;
    transform: rotate(-81deg);
    animation: dokk-state-dot-breathe-right 1.5s ease-in-out infinite;
  }

  @keyframes dokk-state-dot-rotate {
    to {
      transform: rotate(360deg);
    }
  }

  @keyframes dokk-state-dot-breathe-left {
    0%,
    100% {
      transform: rotate(99deg);
    }
    50% {
      transform: rotate(62.5deg);
    }
  }

  @keyframes dokk-state-dot-breathe-right {
    0%,
    100% {
      transform: rotate(-99deg);
    }
    50% {
      transform: rotate(-62.5deg);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .dokk-state-dot__rotor,
    .dokk-state-dot__clip[data-side='left'] .dokk-state-dot__arc,
    .dokk-state-dot__clip[data-side='right'] .dokk-state-dot__arc {
      animation: none;
    }
  }
</style>
