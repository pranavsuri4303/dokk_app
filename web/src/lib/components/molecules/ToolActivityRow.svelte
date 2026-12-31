<script lang="ts">
  import type { Snippet } from 'svelte';
  import Icon from '../atoms/Icon.svelte';
  import type { DokkIconName } from '$lib/icons/catalog';
  import ToolIoCard from './ToolIoCard.svelte';

  let {
    kind = 'tool',
    summary,
    title,
    expanded = $bindable(false),
    children
  }: {
    kind?: 'tool' | 'citation';
    summary: string;
    title?: string;
    expanded?: boolean;
    children?: Snippet;
  } = $props();

  const detailsId = $props.id();
  const kindIcon = $derived<DokkIconName>(
    kind === 'citation' ? 'search' : 'wrench'
  );
  const kindLabel = $derived(kind === 'citation' ? 'Source' : 'Tool');
  const rowTitle = $derived(title ?? kindLabel);
  const showSummary = $derived(summary !== '' && summary !== rowTitle);
  const toggleLabel = $derived(
    showSummary ? `${rowTitle}: ${summary}` : rowTitle
  );

  function toggle() {
    expanded = !expanded;
  }
</script>

<div class="dokk-tool-activity" data-kind={kind} data-expanded={expanded}>
  <button
    type="button"
    class="dokk-tool-activity__toggle"
    aria-expanded={expanded}
    aria-controls={detailsId}
    aria-label={toggleLabel}
    onclick={toggle}
  >
    <span class="dokk-tool-activity__leading">
      {#if expanded}
        <Icon name="chevronUp" size="compact" />
      {:else}
        <span class="dokk-tool-activity__icon-idle">
          <Icon name={kindIcon} size="compact" />
        </span>
        <span class="dokk-tool-activity__chevron-hover">
          <Icon name="chevronDown" size="compact" />
        </span>
      {/if}
    </span>
    <span class="dokk-tool-activity__title">{rowTitle}</span>
    {#if showSummary}
      <span class="dokk-tool-activity__separator" aria-hidden="true"></span>
      <span class="dokk-tool-activity__summary">{summary}</span>
    {/if}
  </button>
  <div
    class="dokk-tool-activity__details"
    id={detailsId}
    hidden={!expanded}
    role="region"
    aria-label="{kindLabel} details"
  >
    {#if children}
      <ToolIoCard>
        {@render children()}
      </ToolIoCard>
    {:else}
      <ToolIoCard output={summary} />
    {/if}
  </div>
</div>

<style>
  .dokk-tool-activity {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    width: 100%;
    min-width: 0;
  }

  .dokk-tool-activity__toggle {
    display: flex;
    align-items: center;
    width: 100%;
    min-width: 0;
    height: var(--dokk-component-toolCallCard-row-height);
    padding: 0;
    border: none;
    background: transparent;
    color: var(--dokk-semantic-onSurfaceTertiary);
    font: var(--dokk-style-row);
    text-align: left;
    cursor: pointer;
    overflow: hidden;
    transition: color var(--dokk-motion-duration-short)
      var(--dokk-motion-easing-standard);
  }

  @media (hover: hover) {
    .dokk-tool-activity__toggle:hover {
      color: var(--dokk-semantic-onSurfaceSecondary);
    }
  }

  .dokk-tool-activity__toggle:focus-visible {
    outline: var(--dokk-borderWidth-focusRing) solid
      var(--dokk-semantic-focusRing);
    outline-offset: calc(-1 * var(--dokk-borderWidth-focusRing));
  }

  .dokk-tool-activity__leading {
    position: relative;
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--dokk-iconSize-sm);
    height: var(--dokk-iconSize-sm);
    margin-right: var(--dokk-component-toolCallCard-leading-gap);
    color: inherit;
  }

  .dokk-tool-activity__icon-idle,
  .dokk-tool-activity__chevron-hover {
    display: inline-flex;
    transition: opacity var(--dokk-motion-duration-short)
      var(--dokk-motion-easing-standard);
  }

  .dokk-tool-activity__chevron-hover {
    position: absolute;
    inset: 0;
    margin: auto;
    opacity: 0;
  }

  .dokk-tool-activity__toggle:focus-visible .dokk-tool-activity__icon-idle {
    opacity: 0;
  }

  .dokk-tool-activity__toggle:focus-visible .dokk-tool-activity__chevron-hover {
    opacity: 1;
  }

  @media (hover: hover) {
    .dokk-tool-activity__toggle:hover .dokk-tool-activity__icon-idle {
      opacity: 0;
    }

    .dokk-tool-activity__toggle:hover .dokk-tool-activity__chevron-hover {
      opacity: 1;
    }
  }

  .dokk-tool-activity__title {
    flex: none;
    font: var(--dokk-style-row);
    font-weight: var(--dokk-font-weight-regular);
    color: inherit;
  }

  .dokk-tool-activity__separator {
    flex: none;
    width: var(--dokk-component-toolCallCard-connector-size);
    height: var(--dokk-component-toolCallCard-connector-size);
    margin: 0 var(--dokk-component-toolCallCard-sep-gap);
    border-radius: var(--dokk-radius-pill);
    corner-shape: var(--dokk-cornerShape-round);
    background: var(--dokk-semantic-onSurfaceMuted);
  }

  .dokk-tool-activity__summary {
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font: var(--dokk-style-row);
    color: inherit;
  }

  .dokk-tool-activity__details[hidden] {
    display: none;
  }

  @media (prefers-reduced-motion: reduce) {
    .dokk-tool-activity__toggle,
    .dokk-tool-activity__icon-idle,
    .dokk-tool-activity__chevron-hover {
      transition: none;
    }
  }
</style>
