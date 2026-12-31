<script lang="ts">
  let { label }: { label: string } = $props();
</script>

<span class="dokk-exit-code-badge">
  <span class="dokk-exit-code-badge__dot" aria-hidden="true"></span>
  {label}
</span>

<style>
  .dokk-exit-code-badge {
    display: inline-flex;
    align-items: center;
    flex: none;
    margin-left: var(--dokk-spacing-sm);
    gap: var(--dokk-spacing-xs);
    padding: var(--dokk-component-badge-padding-y)
      var(--dokk-component-badge-padding-x);
    border-radius: var(--dokk-radius-pill);
    corner-shape: var(--dokk-cornerShape-round);
    background: var(--dokk-semantic-surfaceRaised);
    color: var(--dokk-semantic-onSurfaceSecondary);
    font: var(--dokk-style-badge);
    white-space: nowrap;
  }

  .dokk-exit-code-badge__dot {
    flex: none;
    width: var(--dokk-spacing-xs);
    height: var(--dokk-spacing-xs);
    border-radius: var(--dokk-radius-pill);
    corner-shape: var(--dokk-cornerShape-round);
    background: var(--dokk-semantic-statusDangerPrimary);
  }
</style>
