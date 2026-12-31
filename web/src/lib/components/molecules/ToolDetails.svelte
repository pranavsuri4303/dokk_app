<script lang="ts">
  export type ToolDetailsTone =
    'neutral' | 'info' | 'success' | 'warning' | 'error';

  export interface ToolDetailsField {
    label: string;
    value: string;
  }

  export interface ToolDetailsItem {
    title?: string;
    subtitle?: string;
    description?: string;
    badge?: { label: string; tone?: ToolDetailsTone };
    fields?: readonly ToolDetailsField[];
    lines?: readonly string[];
  }

  let {
    items = [],
    caption,
    empty = 'No details',
    compact = false,
  }: {
    items?: readonly ToolDetailsItem[];
    caption?: string;
    empty?: string;
    compact?: boolean;
  } = $props();

  function itemKey(item: ToolDetailsItem, index: number): string {
    return `${index}:${item.title ?? ''}:${item.subtitle ?? ''}`;
  }
</script>

<div
  class="dokk-tool-details"
  data-compact={compact || undefined}
  data-caption={caption !== undefined || undefined}
>
  {#if caption !== undefined}
    <div class="dokk-tool-details__caption">{caption}</div>
  {/if}
  {#if items.length === 0}
    <p class="dokk-tool-details__empty">{empty}</p>
  {:else}
    <ul class="dokk-tool-details__list">
      {#each items as item, index (itemKey(item, index))}
        <li class="dokk-tool-details__item">
          {#if item.title !== undefined}
            <div class="dokk-tool-details__heading">
              <span class="dokk-tool-details__text">{item.title}</span>
              {#if item.badge}
                <span
                  class="dokk-tool-details__badge"
                  data-tone={item.badge.tone ?? 'neutral'}
                >
                  {item.badge.label}
                </span>
              {/if}
            </div>
          {/if}
          {#if item.subtitle !== undefined}
            <div class="dokk-tool-details__subtitle">
              {item.subtitle}
            </div>
          {/if}
          {#if item.description !== undefined}
            <p class="dokk-tool-details__description">
              {item.description}
            </p>
          {/if}
          {#if item.fields && item.fields.length > 0}
            <dl class="dokk-tool-details__fields">
              {#each item.fields as field (field.label)}
                <div class="dokk-tool-details__field">
                  <dt>{field.label}</dt>
                  <dd>{field.value}</dd>
                </div>
              {/each}
            </dl>
          {/if}
          {#if item.lines && item.lines.length > 0}
            <ul class="dokk-tool-details__lines">
              {#each item.lines as line, lineIndex (`${lineIndex}:${line}`)}
                <li>{line}</li>
              {/each}
            </ul>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .dokk-tool-details {
    margin: var(--dokk-component-toolCallCard-detail-margin) 0
      var(--dokk-component-toolCallCard-detail-margin)
      var(--dokk-component-toolCallCard-detail-margin);
    border: var(--dokk-hairline-width) solid
      color-mix(in srgb, var(--dokk-semantic-onSurface) 6%, transparent);
    border-radius: var(--dokk-radius-xl);
    background: var(--dokk-semantic-codeSurface);
    color: var(--dokk-semantic-onSurfaceSecondary);
    font: var(--dokk-style-subhead);
    overflow: hidden;
  }

  .dokk-tool-details__list {
    list-style: none;
    margin: 0;
    padding: 0;
    max-height: var(--dokk-component-toolCallCard-detail-max-height);
    overflow-y: auto;
  }

  .dokk-tool-details__item,
  .dokk-tool-details__empty {
    margin: 0;
    padding: var(--dokk-component-toolCallCard-detail-padding-y)
      var(--dokk-component-toolCallCard-detail-padding-x);
  }

  .dokk-tool-details__item + .dokk-tool-details__item {
    border-top: var(--dokk-hairline-width) solid
      var(--dokk-semantic-outlineVariant);
  }

  .dokk-tool-details__caption {
    padding: var(--dokk-component-toolCallCard-detail-padding-y)
      var(--dokk-component-toolCallCard-detail-padding-x)
      var(--dokk-spacing-tight);
    color: var(--dokk-semantic-onSurfaceMuted);
    font: var(--dokk-style-small);
  }

  .dokk-tool-details__heading {
    display: flex;
    align-items: baseline;
    gap: var(--dokk-spacing-sm);
    flex-wrap: wrap;
  }

  .dokk-tool-details__text {
    flex: 1;
    min-width: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .dokk-tool-details[data-compact]
    > .dokk-tool-details__list
    > .dokk-tool-details__item {
    padding: var(--dokk-spacing-tight) var(--dokk-spacing-snug);
  }

  .dokk-tool-details[data-compact] .dokk-tool-details__caption {
    padding: var(--dokk-spacing-tight) var(--dokk-spacing-snug)
      var(--dokk-spacing-xs);
  }

  .dokk-tool-details__fields {
    margin: 0;
  }

  .dokk-tool-details__heading + .dokk-tool-details__fields {
    margin-top: var(--dokk-spacing-tight);
  }

  .dokk-tool-details__field {
    display: grid;
    grid-template-columns: 5.5em minmax(0, 1fr);
    gap: var(--dokk-spacing-md);
  }

  .dokk-tool-details__field + .dokk-tool-details__field {
    margin-top: var(--dokk-spacing-xs);
  }

  .dokk-tool-details__field dt {
    color: var(--dokk-semantic-onSurfaceMuted);
  }

  .dokk-tool-details__field dd {
    margin: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .dokk-tool-details__badge {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: var(--dokk-spacing-xs);
    color: var(--dokk-semantic-onSurfaceMuted);
    font: var(--dokk-style-small);
  }

  .dokk-tool-details__badge::before {
    content: '';
    width: var(--dokk-spacing-xs);
    height: var(--dokk-spacing-xs);
    border-radius: var(--dokk-radius-pill);
    corner-shape: var(--dokk-cornerShape-round);
    background: currentColor;
  }

  .dokk-tool-details__badge[data-tone='info'] {
    color: var(--dokk-semantic-accent);
  }
  .dokk-tool-details__badge[data-tone='success'] {
    color: var(--dokk-semantic-statusSuccessPrimary);
  }
  .dokk-tool-details__badge[data-tone='warning'] {
    color: var(--dokk-semantic-statusWarnPrimary);
  }
  .dokk-tool-details__badge[data-tone='error'] {
    color: var(--dokk-semantic-statusDangerPrimary);
  }

  .dokk-tool-details__subtitle {
    margin-top: var(--dokk-spacing-hair);
    color: var(--dokk-semantic-onSurfaceTertiary);
    font: var(--dokk-style-small);
    overflow-wrap: anywhere;
  }

  .dokk-tool-details__description {
    margin: var(--dokk-spacing-tight) 0;
    color: var(--dokk-semantic-onSurfaceMuted);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .dokk-tool-details__lines {
    margin: var(--dokk-spacing-tight) 0 0;
    padding-inline-start: var(--dokk-spacing-lg);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .dokk-tool-details__lines li:not(:first-child) {
    margin-top: var(--dokk-spacing-xs);
  }
</style>
