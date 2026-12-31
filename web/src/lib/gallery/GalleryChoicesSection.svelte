<script lang="ts">
  import Checkbox from '$components/atoms/Checkbox.svelte';
  import Label from '$components/atoms/Label.svelte';
  import Slider from '$components/atoms/Slider.svelte';
  import Switch from '$components/atoms/Switch.svelte';
  import Toggle from '$components/atoms/Toggle.svelte';
  import RadioGroup from '$components/molecules/RadioGroup.svelte';
  import GallerySection from './GallerySection.svelte';
  import { RADIO_OPTIONS } from './fixtures';

  let checked = $state(true);
  let switched = $state(true);
  let pressed = $state(false);
  let radioValue = $state('flash');
  let sliderValue = $state(42);
</script>

<GallerySection id="choices" title="Choices">
  <div class="gallery__row">
    <Checkbox bind:checked label="Checkbox" />
    <Checkbox checked={false} disabled label="Disabled" />
    <Switch bind:checked={switched} label="Switch" />
    <Toggle bind:pressed>Toggle</Toggle>
  </div>
  <RadioGroup
    bind:value={radioValue}
    options={RADIO_OPTIONS}
    ariaLabel="Model class"
  />
  <Label>Slider {sliderValue}</Label>
  <Slider bind:value={sliderValue} ariaLabel="Gallery slider" />
  <Slider value={20} disabled ariaLabel="Disabled slider" />
  <p class="gallery__muted">
    Checked: {checked} · Switch: {switched} · Toggle: {pressed}
    · Radio: {radioValue}
  </p>
</GallerySection>
