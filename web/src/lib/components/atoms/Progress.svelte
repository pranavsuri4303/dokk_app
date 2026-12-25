<script lang="ts">
  let {
    value = 0,
    max = 100,
    ariaLabel = 'Progress'
  }: {
    value?: number;
    max?: number;
    ariaLabel?: string;
  } = $props();

  const pct = $derived(Math.max(0, Math.min(100, (value / max) * 100)));
</script>

<div
  class="dokk-progress"
  role="progressbar"
  aria-label={ariaLabel}
  aria-valuemin={0}
  aria-valuemax={max}
  aria-valuenow={value}
>
  <span class="dokk-progress__bar" style:width="{pct}%"></span>
</div>

<style>
  .dokk-progress {
    width: 100%;
    height: var(--dokk-spacing-xs);
    border-radius: var(--dokk-radius-pill);
    background: var(--dokk-semantic-surfaceContainerHigh);
    overflow: hidden;
  }

  .dokk-progress__bar {
    display: block;
    height: 100%;
    background: var(--dokk-semantic-accent);
    border-radius: inherit;
    transition: width var(--dokk-motion-duration-medium) var(--dokk-motion-easing-standard);
  }
</style>
