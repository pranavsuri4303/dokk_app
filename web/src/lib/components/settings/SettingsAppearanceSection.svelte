<script lang="ts">
  import RadioGroup from '../molecules/RadioGroup.svelte';
  import ThemeSwitch from '../molecules/ThemeSwitch.svelte';
  import { preferences, type DensityId } from '$stores/preferences.svelte';

  const densityOptions: { value: DensityId; label: string }[] = [
    { value: 'comfortable', label: 'Comfortable' },
    { value: 'compact', label: 'Compact' }
  ];

  function densityGetter(): string {
    return preferences.density;
  }

  function densitySetter(value: string): void {
    if (value !== 'compact' && value !== 'comfortable') return;
    preferences.applyDensity(value);
  }
</script>

<div class="settings-appearance">
  <section class="settings-appearance__card" aria-labelledby="settings-theme-heading">
    <h3 id="settings-theme-heading" class="settings-appearance__card-title">
      Theme
    </h3>
    <p class="settings-appearance__card-lead">
      Named dark presets on the Dokk token set. Zinc is the default.
    </p>
    <ThemeSwitch />
  </section>

  <section
    class="settings-appearance__card"
    aria-labelledby="settings-density-heading"
  >
    <h3 id="settings-density-heading" class="settings-appearance__card-title">
      Density
    </h3>
    <p class="settings-appearance__card-lead">
      Compact tightens row heights using design tokens on this device.
    </p>
    <RadioGroup
      bind:value={
        densityGetter,
        densitySetter
      }
      options={densityOptions}
      name="settings-density"
      ariaLabel="Interface density"
    />
  </section>
</div>

<style>
  .settings-appearance {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-lg);
  }

  .settings-appearance__card {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-md);
    padding: var(--dokk-spacing-lg);
    border-radius: var(--dokk-radius-xxl);
    border: var(--dokk-borderWidth-thin) solid var(--dokk-comp-settings-card-border);
    background: var(--dokk-comp-settings-card-bg);
  }

  .settings-appearance__card-title {
    margin: 0;
    font: var(--dokk-style-title);
    color: var(--dokk-semantic-onSurface);
  }

  .settings-appearance__card-lead {
    margin: 0;
    font: var(--dokk-style-body);
    color: var(--dokk-semantic-onSurfaceSecondary);
  }
</style>