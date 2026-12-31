<script lang="ts">
  import ApprovalCard from '../molecules/ApprovalCard.svelte';
  import Composer from '../molecules/Composer.svelte';
  import type { ApprovalView } from '$lib/api/types';

  let {
    approvals = [],
    decidingApprovalId = null,
    disabled = false,
    streaming = false,
    hero = false,
    onsend,
    onstop,
    onapprove,
    onreject,
  }: {
    approvals?: ApprovalView[];
    decidingApprovalId?: string | null;
    disabled?: boolean;
    streaming?: boolean;
    hero?: boolean;
    onsend: (text: string) => void;
    onstop: () => void;
    onapprove?: (id: string) => void;
    onreject?: (id: string) => void;
  } = $props();
</script>

<div class="dokk-chat-dock" data-hero={hero || undefined}>
  {#if approvals.length > 0}
    <div class="dokk-chat-dock__approvals" aria-label="Pending approvals">
      {#each approvals as approval (approval.id)}
        <ApprovalCard
          {approval}
          busy={decidingApprovalId === approval.id}
          onallow={() => onapprove?.(approval.id)}
          onreject={() => onreject?.(approval.id)}
        />
      {/each}
    </div>
  {/if}

  <Composer {disabled} {streaming} {hero} {onsend} {onstop} />
</div>

<style>
  .dokk-chat-dock {
    position: relative;
    z-index: var(--dokk-zIndex-sticky);
    width: min(
      100%,
      calc(
        var(--dokk-chat-composer-width, var(--dokk-layout-content-maxWidth)) +
          2 * var(--dokk-layout-composer-sideClearance)
      )
    );
    margin: 0 auto;
    padding-top: var(--dokk-layout-composer-fade);
    background: linear-gradient(
      180deg,
      color-mix(in srgb, var(--dokk-semantic-background) 0%, transparent) 0,
      var(--dokk-semantic-background) var(--dokk-layout-composer-fade)
    );
  }

  .dokk-chat-dock[data-hero] {
    padding-top: 0;
    background: none;
  }

  .dokk-chat-dock__approvals {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-layout-composer-stackGap);
    margin: 0 auto;
    max-width: var(
      --dokk-chat-composer-width,
      var(--dokk-layout-content-maxWidth)
    );
    width: 100%;
    padding: 0 var(--dokk-layout-composer-sideClearance)
      var(--dokk-layout-composer-dockInset);
  }
</style>
