<script lang="ts">
  import Button from '$components/atoms/Button.svelte';
  import ProvidersPanel from '$components/settings/ProvidersPanel.svelte';
  import SettingsAppearanceSection from '$components/settings/SettingsAppearanceSection.svelte';
  import SettingsShell from '$components/settings/SettingsShell.svelte';
  import {
    preferences,
    SETTINGS_SECTIONS,
  } from '$stores/preferences.svelte';
  import GallerySection from './GallerySection.svelte';

  let settingsOpen = $state(false);
  let settingsSection = $state('appearance');

  function selectSection(id: string) {
    if (id === 'appearance' || id === 'providers') settingsSection = id;
  }

  function changeDensity(value: string) {
    if (value === 'compact' || value === 'comfortable') {
      preferences.applyDensity(value);
    }
  }
</script>

<GallerySection id="settings" title="Settings preview">
  <p class="gallery__muted">
    Appearance uses local theme and density. The settings shell opens without a
    session. Providers stay empty until a signed-in session exists.
  </p>
  <div class="gallery__row">
    <Button
      variant="secondary"
      size="sm"
      onclick={() => {
        settingsSection = 'appearance';
        settingsOpen = true;
      }}
    >
      Open settings
    </Button>
  </div>
  <SettingsAppearanceSection
    density={preferences.density}
    ondensitychange={changeDensity}
  />
  <SettingsShell
    bind:open={settingsOpen}
    density={preferences.density}
    sections={[...SETTINGS_SECTIONS]}
    section={settingsSection}
    onselectsection={selectSection}
    onclose={() => {
      settingsOpen = false;
    }}
  >
    {#snippet appearance()}
      <SettingsAppearanceSection
        density={preferences.density}
        ondensitychange={changeDensity}
      />
    {/snippet}
    {#snippet providers()}
      <ProvidersPanel embedded connections={[]} state="idle" />
    {/snippet}
  </SettingsShell>
</GallerySection>
