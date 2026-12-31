<script lang="ts">
  import Icon from '../atoms/Icon.svelte';
  import IconButton from '../atoms/IconButton.svelte';
  import SearchField from '../molecules/SearchField.svelte';

  let {
    collapsed = false,
    search = '',
    onsearch,
    onnewchat,
  }: {
    collapsed?: boolean;
    search?: string;
    onsearch?: (query: string) => void;
    onnewchat?: () => void;
  } = $props();

  function handleSearchInput(event: Event) {
    const target = event.currentTarget as HTMLInputElement | null;
    onsearch?.(target?.value ?? search);
  }
</script>

{#if collapsed}
  <div class="dokk-sidebar-search dokk-sidebar-search--rail">
    <IconButton
      icon="plus"
      label="New chat"
      variant="ghost"
      size="sm"
      onclick={onnewchat}
    />
  </div>
{:else}
  <div class="dokk-sidebar-search">
    <button
      type="button"
      class="dokk-sidebar-search__new-chat"
      onclick={onnewchat}
    >
      <span class="dokk-sidebar-search__new-chat-icon" aria-hidden="true">
        <Icon name="plus" size="sm" />
      </span>
      <span>New chat</span>
    </button>

    <div class="dokk-sidebar-search__field">
      <SearchField
        value={search}
        ariaLabel="Search chats"
        oninput={handleSearchInput}
      />
    </div>
  </div>
{/if}

<style>
  .dokk-sidebar-search {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-sm);
    padding: 0 0 var(--dokk-spacing-tight);
    flex: none;
  }

  .dokk-sidebar-search--rail {
    justify-content: center;
    align-items: flex-start;
    padding: 0 0 var(--dokk-spacing-md);
  }

  .dokk-sidebar-search--rail :global(.dokk-icon-btn) {
    width: var(--dokk-component-sidebar-rail-control);
    height: var(--dokk-component-sidebar-rail-control);
    border-radius: var(--dokk-radius-lg);
  }

  .dokk-sidebar-search__new-chat {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--dokk-component-sidebar-label-gap);
    width: 100%;
    height: var(--dokk-component-sidebar-new-session-height);
    padding: var(--dokk-spacing-sm) var(--dokk-component-sidebar-row-pad);
    margin: 0 var(--dokk-component-sidebar-paint-inset);
    box-sizing: border-box;
    border: var(--dokk-hairline-width) solid
      var(--dokk-semantic-surfaceContainerHigh);
    border-radius: var(--dokk-radius-lg);
    background: var(--dokk-semantic-surfaceRaised);
    color: var(--dokk-semantic-onSurface);
    font: var(--dokk-style-bodyStrong);
    text-align: center;
    cursor: pointer;
    transition: background-color var(--dokk-motion-duration-short)
      var(--dokk-motion-easing-inOut);
  }

  .dokk-sidebar-search__new-chat:hover {
    background: var(--dokk-semantic-surfaceContainerHigh);
  }

  .dokk-sidebar-search__new-chat:focus-visible {
    outline: var(--dokk-borderWidth-focusRing) solid
      var(--dokk-semantic-focusRing);
    outline-offset: calc(var(--dokk-borderWidth-focusRing) * -1);
  }

  .dokk-sidebar-search__new-chat-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--dokk-semantic-onSurfaceSecondary);
  }

  .dokk-sidebar-search__field {
    padding: 0 var(--dokk-component-sidebar-paint-inset);
  }

  .dokk-sidebar-search__field :global(div.dokk-input-wrap) {
    height: var(--dokk-component-input-height);
    padding-left: calc(
      var(--dokk-spacing-sm) + var(--dokk-iconSize-sm) + var(--dokk-spacing-sm)
    );
    border-color: transparent;
    background: var(--dokk-semantic-surfaceContainerLow);
  }

  .dokk-sidebar-search__field :global(div.dokk-input-wrap:focus-within) {
    border-color: var(--dokk-semantic-focusRing);
    box-shadow: none;
  }

  .dokk-sidebar-search__field :global(.dokk-input::placeholder) {
    color: var(--dokk-semantic-onSurfaceMuted);
  }

  .dokk-sidebar-search__field :global(.dokk-search > .dokk-icon) {
    left: var(--dokk-spacing-sm);
    color: var(--dokk-semantic-onSurfaceMuted);
  }
</style>
