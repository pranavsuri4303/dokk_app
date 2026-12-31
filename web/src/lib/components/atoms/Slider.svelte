<script lang="ts">
  import { Slider } from 'bits-ui';

  let {
    value = $bindable(0),
    min = 0,
    max = 100,
    step = 1,
    disabled = false,
    ariaLabel = 'Slider'
  }: {
    value?: number;
    min?: number;
    max?: number;
    step?: number;
    disabled?: boolean;
    ariaLabel?: string;
  } = $props();
</script>

<div class="dokk-slider" data-disabled={disabled}>
  <Slider.Root
    class="dokk-slider__root"
    type="single"
    bind:value
    {min}
    {max}
    {step}
    {disabled}
    aria-label={ariaLabel}
  >
    {#snippet children({ thumbItems })}
      <span class="dokk-slider__track">
        <Slider.Range class="dokk-slider__range" />
      </span>
      {#each thumbItems as thumb (thumb.index)}
        <Slider.Thumb
          class="dokk-slider__thumb"
          index={thumb.index}
          aria-label={ariaLabel}
        />
      {/each}
    {/snippet}
  </Slider.Root>
</div>

<style>
  .dokk-slider {
    width: 100%;
  }

  .dokk-slider[data-disabled='true'] {
    opacity: var(--dokk-opacity-disabled);
  }

  .dokk-slider :global(.dokk-slider__root) {
    position: relative;
    display: flex;
    align-items: center;
    width: 100%;
    height: var(--dokk-controlSize-sm-height);
    touch-action: none;
    user-select: none;
  }

  .dokk-slider__track {
    position: relative;
    width: 100%;
    height: var(--dokk-spacing-xs);
    border-radius: var(--dokk-radius-pill);
    background: var(--dokk-semantic-surfaceContainerHigh);
    overflow: hidden;
  }

  .dokk-slider :global(.dokk-slider__range) {
    height: 100%;
    background: var(--dokk-semantic-accent);
  }

  .dokk-slider :global(.dokk-slider__thumb) {
    display: block;
    width: var(--dokk-iconSize-md);
    height: var(--dokk-iconSize-md);
    border-radius: var(--dokk-radius-pill);
    border: var(--dokk-borderWidth-thin) solid var(--dokk-semantic-accent);
    background: var(--dokk-semantic-surfaceRaised);
    cursor: pointer;
  }

  .dokk-slider[data-disabled='true'] :global(.dokk-slider__thumb) {
    cursor: not-allowed;
  }

  .dokk-slider :global(.dokk-slider__thumb:focus-visible) {
    outline: var(--dokk-borderWidth-focusRing) solid
      var(--dokk-semantic-focusRing);
    outline-offset: var(--dokk-borderWidth-focusRing);
  }
</style>
