<script lang="ts">
  import { onMount } from 'svelte';
  import { Dialog } from 'bits-ui';
  import IconButton from '../atoms/IconButton.svelte';
  import SettingsAppearanceSection from './SettingsAppearanceSection.svelte';
  import ProvidersPanel from './ProvidersPanel.svelte';
  import {
    preferences,
    SETTINGS_SECTIONS,
    type SettingsSectionId
  } from '$stores/preferences.svelte';
  import { connections } from '$stores/connections.svelte';

  const sectionIds = SETTINGS_SECTIONS.map((section) => section.id);

  $effect(() => {
    if (preferences.settingsOpen && preferences.section === 'providers') {
      void connections.load();
    }
  });

  function selectSectionByIndex(index: number) {
    const id = sectionIds[index];
    if (!id) return;
    preferences.selectSection(id);
  }

  function onNavKeydown(event: KeyboardEvent, index: number) {
    if (event.key === 'ArrowDown') {
      event.preventDefault();
      selectSectionByIndex((index + 1) % sectionIds.length);
    } else if (event.key === 'ArrowUp') {
      event.preventDefault();
      selectSectionByIndex((index - 1 + sectionIds.length) % sectionIds.length);
    } else if (event.key === 'Home') {
      event.preventDefault();
      selectSectionByIndex(0);
    } else if (event.key === 'End') {
      event.preventDefault();
      selectSectionByIndex(sectionIds.length - 1);
    }
  }

  function sectionButtonId(id: SettingsSectionId): string {
    return `settings-nav-${id}`;
  }

  function sectionPanelId(id: SettingsSectionId): string {
    return `settings-panel-${id}`;
  }

  onMount(() => {
    preferences.hydrate();
    preferences.mountHashSync();
    return () => preferences.unmountHashSync();
  });
</script>

<Dialog.Root
  bind:open={preferences.settingsOpen}
  onOpenChange={(open) => {
    if (!open) {
      connections.closePanel();
      preferences.closeSettings();
    }
  }}
>
  <Dialog.Portal>
    <Dialog.Overlay class="settings__overlay" />
    <Dialog.Content
      class="settings__content"
      data-density={preferences.density}
      aria-describedby="settings-dialog-description"
    >
      <Dialog.Title class="sr-only">Settings</Dialog.Title>
      <Dialog.Description id="settings-dialog-description" class="sr-only">
        Workspace preferences for appearance and providers.
      </Dialog.Description>

      <div class="settings__layout">
        <nav class="settings__nav" aria-label="Settings sections">
          <p class="settings__nav-title">Settings</p>
          <ul class="settings__nav-list" role="tablist">
            {#each SETTINGS_SECTIONS as section, index (section.id)}
              <li>
                <button
                  type="button"
                  id={sectionButtonId(section.id)}
                  class="settings__nav-item"
                  role="tab"
                  aria-selected={preferences.section === section.id}
                  aria-controls={sectionPanelId(section.id)}
                  tabindex={preferences.section === section.id ? 0 : -1}
                  data-active={preferences.section === section.id}
                  onclick={() => preferences.selectSection(section.id)}
                  onkeydown={(event) => onNavKeydown(event, index)}
                >
                  {section.label}
                </button>
              </li>
            {/each}
          </ul>
        </nav>

        <div class="settings__main">
          <header class="settings__header">
            <div class="settings__header-text">
              <h2 class="settings__section-title">
                {preferences.activeSection.label}
              </h2>
              <p class="settings__section-description">
                {preferences.activeSection.description}
              </p>
            </div>
            <Dialog.Close>
              {#snippet child({ props })}
                <IconButton
                  icon="x"
                  label="Close settings"
                  variant="ghost"
                  size="sm"
                  {...props}
                />
              {/snippet}
            </Dialog.Close>
          </header>

          <div class="settings__panels" role="presentation">
            {#each SETTINGS_SECTIONS as section (section.id)}
              <div
                id={sectionPanelId(section.id)}
                class="settings__panel"
                role="tabpanel"
                aria-labelledby={sectionButtonId(section.id)}
                hidden={preferences.section !== section.id}
                tabindex="0"
              >
                {#if section.id === 'appearance'}
                  <SettingsAppearanceSection />
                {:else if section.id === 'providers'}
                  <ProvidersPanel embedded />
                {/if}
              </div>
            {/each}
          </div>
        </div>
      </div>
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>

<style>
  :global(.settings__overlay) {
    position: fixed;
    inset: 0;
    z-index: var(--dokk-zIndex-overlay);
    background: color-mix(
      in srgb,
      var(--dokk-semantic-surfaceDim) 72%,
      transparent
    );
  }

  :global(.settings__content) {
    position: fixed;
    top: 50%;
    left: 50%;
    z-index: var(--dokk-zIndex-modal);
    display: flex;
    flex-direction: column;
    width: min(
      var(--dokk-layout-settings-width),
      calc(100vw - var(--dokk-spacing-lg))
    );
    height: min(
      var(--dokk-layout-settings-height),
      calc(100vh - var(--dokk-spacing-lg))
    );
    max-height: calc(100vh - var(--dokk-spacing-lg));
    transform: translate(-50%, -50%);
    padding: var(--dokk-spacing-md);
    border-radius: var(--dokk-radius-panel);
    border: var(--dokk-borderWidth-thin) solid var(--dokk-comp-dialog-border);
    background: var(--dokk-comp-dialog-bg);
    color: var(--dokk-semantic-onSurface);
    box-shadow: var(--dokk-elevation-shadow-level3);
    overflow: hidden;
  }

  .settings__layout {
    display: grid;
    grid-template-columns: var(--dokk-layout-settings-navWidth) minmax(0, 1fr);
    gap: var(--dokk-spacing-md);
    flex: 1;
    min-height: 0;
  }

  .settings__nav {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-sm);
    min-height: 0;
    padding: var(--dokk-spacing-sm);
    border-radius: var(--dokk-radius-lg);
    background: var(--dokk-semantic-surfaceContainerLow);
  }

  .settings__nav-title {
    margin: 0;
    padding: var(--dokk-spacing-sm) var(--dokk-spacing-md);
    font: var(--dokk-style-caption);
    color: var(--dokk-semantic-onSurfaceMuted);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .settings__nav-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-xs);
  }

  .settings__nav-item {
    display: flex;
    align-items: center;
    width: 100%;
    height: var(--dokk-layout-settings-navItemHeight);
    padding: 0 var(--dokk-spacing-md);
    border: none;
    border-radius: var(--dokk-radius-lg);
    background: transparent;
    color: var(--dokk-semantic-onSurfaceSecondary);
    font: var(--dokk-style-body);
    text-align: left;
    cursor: pointer;
  }

  :global(.settings__content[data-density='compact']) .settings__nav-item {
    height: var(--dokk-density-rowHeight-compact);
  }

  :global(.settings__content[data-density='comfortable']) .settings__nav-item {
    height: var(--dokk-density-rowHeight-comfortable);
  }

  .settings__nav-item:hover {
    background: var(--dokk-semantic-surfaceContainerHigh);
    color: var(--dokk-semantic-onSurface);
  }

  .settings__nav-item[data-active='true'] {
    background: var(--dokk-semantic-surfaceRaised);
    color: var(--dokk-semantic-onSurface);
    font: var(--dokk-style-bodyStrong);
  }

  .settings__main {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    border-radius: var(--dokk-radius-lg);
    background: var(--dokk-semantic-surface);
  }

  .settings__header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--dokk-spacing-md);
    padding: var(--dokk-spacing-lg) var(--dokk-spacing-lg) var(--dokk-spacing-sm);
    flex-shrink: 0;
  }

  .settings__header-text {
    min-width: 0;
  }

  .settings__section-title {
    margin: 0;
    font: var(--dokk-style-headline);
    color: var(--dokk-semantic-onSurface);
  }

  .settings__section-description {
    margin: var(--dokk-spacing-xs) 0 0;
    font: var(--dokk-style-body);
    color: var(--dokk-semantic-onSurfaceSecondary);
  }

  .settings__panels {
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }

  .settings__panel {
    height: 100%;
    overflow-y: auto;
    padding: 0 var(--dokk-spacing-lg) var(--dokk-spacing-lg);
  }

  .settings__panel[hidden] {
    display: none;
  }

  @media (max-width: 767px) {
    :global(.settings__content) {
      top: 0;
      left: 0;
      width: 100vw;
      height: 100vh;
      max-height: 100vh;
      transform: none;
      border-radius: 0;
      padding: var(--dokk-spacing-sm);
    }

    .settings__layout {
      grid-template-columns: 1fr;
      grid-template-rows: auto minmax(0, 1fr);
    }

    .settings__nav-list {
      flex-direction: row;
      overflow-x: auto;
    }

    .settings__nav-item {
      flex-shrink: 0;
      width: auto;
    }
  }
</style>