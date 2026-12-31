<script lang="ts">
  import Icon from '../atoms/Icon.svelte';

  export interface WebCardSource {
    url: string;
    title?: string;
    snippet?: string;
    publishedAt?: string;
  }

  let {
    kind,
    answer = '',
    sources = [],
    url = '',
    statusCode,
    truncated = false,
    noResultsLabel = 'No results',
    sourcesTruncatedLabel = 'Sources truncated',
    httpLabel = 'HTTP',
    contentTruncatedLabel = 'Content truncated',
  }: {
    kind: 'search' | 'fetch';
    answer?: string;
    sources?: readonly WebCardSource[];
    url?: string;
    statusCode?: number;
    truncated?: boolean;
    noResultsLabel?: string;
    sourcesTruncatedLabel?: string;
    httpLabel?: string;
    contentTruncatedLabel?: string;
  } = $props();

  const empty = $derived(answer === '' && sources.length === 0);

  function safeHref(value: string): string | undefined {
    try {
      const { protocol } = new URL(value);
      return protocol === 'http:' || protocol === 'https:' ? value : undefined;
    } catch {
      return undefined;
    }
  }

  function linkLabel(value: string, title: string | undefined): string {
    if (title !== undefined && title !== '') return title;
    try {
      const { hostname } = new URL(value);
      return hostname === '' ? value : hostname;
    } catch {
      return value;
    }
  }
</script>

{#snippet safeLink(hrefValue: string, label: string, className: string)}
  {#if safeHref(hrefValue) === undefined}
    <span class={className}>{label}</span>
  {:else}
    <a
      class={className}
      href={safeHref(hrefValue)}
      target="_blank"
      rel="noopener noreferrer"
    >
      <span class="dokk-web-card__icon">
        <Icon name="link" size="compact" />
      </span>
      {label}
    </a>
  {/if}
{/snippet}

{#if kind === 'search'}
  <div class="dokk-web-card" data-web="search">
    {#if answer !== ''}
      <div class="dokk-web-card__answer">{answer}</div>
    {/if}
    {#if empty}
      <div class="dokk-web-card__empty">{noResultsLabel}</div>
    {:else}
      <ol class="dokk-web-card__sources">
        {#each sources as source, index (`${index}:${source.url}`)}
          <li class="dokk-web-card__source" value={index + 1}>
            {@render safeLink(
              source.url,
              linkLabel(source.url, source.title),
              'dokk-web-card__source-link',
            )}
            {#if source.snippet}
              <div class="dokk-web-card__snippet">
                {source.snippet}
              </div>
            {/if}
            {#if source.publishedAt}
              <div class="dokk-web-card__published">
                {source.publishedAt}
              </div>
            {/if}
          </li>
        {/each}
      </ol>
    {/if}
    {#if truncated}
      <div class="dokk-web-card__truncated">{sourcesTruncatedLabel}</div>
    {/if}
  </div>
{:else}
  <div class="dokk-web-card dokk-web-card--fetch" data-web="fetch">
    {@render safeLink(url, url, 'dokk-web-card__fetch-url')}
    <div class="dokk-web-card__fetch-meta">
      {#if statusCode !== undefined}
        <span class="dokk-web-card__status">{httpLabel} {statusCode}</span>
      {/if}
      {#if truncated}
        <span class="dokk-web-card__truncated">{contentTruncatedLabel}</span>
      {/if}
    </div>
  </div>
{/if}

<style>
  .dokk-web-card {
    margin: var(--dokk-component-toolCallCard-detail-margin) 0
      var(--dokk-component-toolCallCard-detail-margin)
      var(--dokk-component-toolCallCard-detail-margin);
    padding: var(--dokk-spacing-md) var(--dokk-spacing-mdPlus);
    color: var(--dokk-semantic-onCodeSurface);
    background: var(--dokk-semantic-codeSurface);
    border-radius: var(--dokk-radius-xl);
  }

  .dokk-web-card__answer {
    margin-bottom: var(--dokk-spacing-sm);
    font: var(--dokk-style-body);
    white-space: pre-wrap;
    overflow-wrap: break-word;
  }

  .dokk-web-card__sources {
    margin: 0;
    padding-left: 2.5em;
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-snug);
    max-height: var(--dokk-component-toolCallCard-web-sources-max-height);
    overflow-y: auto;
  }

  .dokk-web-card__source {
    min-width: 0;
  }

  .dokk-web-card__source-link,
  .dokk-web-card__fetch-url {
    color: var(--dokk-semantic-accent);
    font: var(--dokk-style-bodyStrong);
    word-break: break-word;
    text-decoration: none;
  }

  .dokk-web-card__icon {
    display: inline-flex;
    vertical-align: middle;
    margin-right: var(--dokk-spacing-xs);
  }

  .dokk-web-card__source-link:focus-visible,
  .dokk-web-card__fetch-url:focus-visible {
    text-decoration: underline dotted;
    text-underline-offset: var(--dokk-spacing-hair);
    outline: var(--dokk-borderWidth-focusRing) solid
      var(--dokk-semantic-focusRing);
  }

  @media (hover: hover) {
    .dokk-web-card__source-link:hover,
    .dokk-web-card__fetch-url:hover {
      text-decoration: underline dotted;
      text-underline-offset: var(--dokk-spacing-hair);
    }
  }

  .dokk-web-card__snippet {
    margin-top: var(--dokk-spacing-xxxs);
    color: var(--dokk-semantic-onSurfaceSecondary);
    font: var(--dokk-style-subhead);
    word-break: break-word;
  }

  .dokk-web-card__published,
  .dokk-web-card__truncated,
  .dokk-web-card__empty,
  .dokk-web-card__status {
    font: var(--dokk-style-subhead);
  }

  .dokk-web-card__published,
  .dokk-web-card__truncated {
    margin-top: var(--dokk-spacing-xxxs);
    color: var(--dokk-semantic-onSurfaceTertiary);
  }

  .dokk-web-card__truncated {
    margin-top: var(--dokk-spacing-sm);
  }

  .dokk-web-card__empty {
    color: var(--dokk-semantic-onSurfaceSecondary);
  }

  .dokk-web-card--fetch {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-tight);
  }

  .dokk-web-card__fetch-url {
    font-family: var(--dokk-font-family-mono);
    font-size: var(--dokk-font-size-subhead);
    font-weight: var(--dokk-font-weight-medium);
    line-height: var(--dokk-lineHeight-subhead);
    word-break: break-all;
  }

  .dokk-web-card__fetch-meta {
    display: flex;
    align-items: baseline;
    gap: var(--dokk-spacing-md);
  }

  .dokk-web-card__status {
    color: var(--dokk-semantic-onSurfaceSecondary);
  }

  .dokk-web-card--fetch .dokk-web-card__truncated {
    margin-top: 0;
  }
</style>
