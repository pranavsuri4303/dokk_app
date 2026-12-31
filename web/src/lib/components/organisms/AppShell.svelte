<script lang="ts">
  import Sidebar from './Sidebar.svelte';
  import IconButton from '../atoms/IconButton.svelte';
  import { sidebar } from '$stores/sidebar.svelte';
  import { layout } from '$stores/layout.svelte';

  type ChatItem = {
    id: string;
    title: string;
    updatedAtSec?: number;
  };

  let {
    chats = [],
    activeChatId = '',
    onnewchat,
    onselectchat,
    onsearch,
    chatsLoading = false,
    chatsError = null,
    onretrychats,
    userName = '',
    onsignout,
    onsettings,
    sidebarWidth = '',
    rightOpen = false,
    right,
    children,
  }: {
    chats?: ChatItem[];
    activeChatId?: string;
    onnewchat?: () => void;
    onselectchat?: (id: string) => void;
    onsearch?: (query: string) => void;
    chatsLoading?: boolean;
    chatsError?: string | null;
    onretrychats?: () => void;
    userName?: string;
    onsignout?: () => void;
    onsettings?: () => void;
    sidebarWidth?: string;
    rightOpen?: boolean;
    right?: import('svelte').Snippet;
    children?: import('svelte').Snippet;
  } = $props();

  let search = $state('');
  let sidebarBase = 0;
  let rightbarBase = 0;

  const cols = $derived(layout.columns(rightOpen));
  const rightbarMax = $derived(layout.rightbarMax(rightOpen));
  const drawerWidth = $derived(layout.drawerWidth());
  const sidebarCollapsed = $derived(layout.sidebarCollapsed);
  const drawer = $derived(layout.drawer);
  const showSidebarHandle = $derived(!drawer && !sidebarCollapsed);
  const showRightHandle = $derived(rightOpen && !drawer && cols.rightbar > 0);
  const gridTemplate = $derived(
    `${cols.sidebar}px minmax(${cols.rightbar === 0 ? 0 : layout.metrics.centerMin}px, 1fr) minmax(0px, ${rightbarMax}px)`,
  );

  function handleSearch(query: string) {
    search = query;
    onsearch?.(query);
  }

  function observeFrame(node: HTMLDivElement) {
    layout.hydrate();
    const measure = () => {
      const width = node.getBoundingClientRect().width;
      if (width > 0) layout.setViewportWidth(width);
    };
    measure();
    const observer = new ResizeObserver(() => measure());
    observer.observe(node);
    return () => observer.disconnect();
  }

  function startDrag(side: 'sidebar' | 'rightbar') {
    layout.dragging = true;
    layout.animating = false;
    if (side === 'sidebar') sidebarBase = cols.sidebar;
    else {
      layout.ensureRightbarWidth();
      rightbarBase = cols.rightbar || layout.rightbarPreference(true);
    }
  }

  function dragBy(side: 'sidebar' | 'rightbar', dx: number) {
    if (side === 'sidebar') layout.setSidebarWidth(sidebarBase + dx);
    else layout.setRightbarWidth(rightbarBase - dx);
  }

  function endDrag() {
    layout.dragging = false;
  }

  function onHandlePointerDown(
    side: 'sidebar' | 'rightbar',
    event: PointerEvent,
  ) {
    if (event.button !== 0) return;
    const handle = event.currentTarget as HTMLDivElement;
    event.preventDefault();
    handle.setPointerCapture(event.pointerId);
    const origin = event.clientX;
    let moved = false;
    let frame: number | null = null;
    let latest = origin;
    startDrag(side);

    const onMove = (ev: PointerEvent) => {
      if (ev.pointerId !== event.pointerId) return;
      latest = ev.clientX;
      if (ev.clientX !== origin) moved = true;
      if (!moved) return;
      frame ??= requestAnimationFrame(() => {
        frame = null;
        dragBy(side, latest - origin);
      });
    };
    const onUp = (ev: PointerEvent) => {
      if (ev.pointerId !== event.pointerId) return;
      if (moved || ev.clientX !== origin) dragBy(side, ev.clientX - origin);
      cleanup();
    };
    const cleanup = () => {
      if (frame !== null) cancelAnimationFrame(frame);
      handle.removeEventListener('pointermove', onMove);
      handle.removeEventListener('pointerup', onUp);
      handle.removeEventListener('pointercancel', onUp);
      if (handle.hasPointerCapture(event.pointerId)) {
        handle.releasePointerCapture(event.pointerId);
      }
      endDrag();
    };
    handle.addEventListener('pointermove', onMove);
    handle.addEventListener('pointerup', onUp);
    handle.addEventListener('pointercancel', onUp);
  }

  function onHandleKey(side: 'sidebar' | 'rightbar', event: KeyboardEvent) {
    const step = event.shiftKey
      ? layout.metrics.sidebarMin / 4
      : layout.metrics.drawerReserve / 4;
    if (event.key === 'ArrowLeft') {
      event.preventDefault();
      if (side === 'sidebar') layout.setSidebarWidth(layout.sidebarWidth - step);
      else
        layout.setRightbarWidth(
          (layout.rightbarWidth ?? layout.rightbarPreference(true)) + step,
        );
    } else if (event.key === 'ArrowRight') {
      event.preventDefault();
      if (side === 'sidebar') layout.setSidebarWidth(layout.sidebarWidth + step);
      else
        layout.setRightbarWidth(
          (layout.rightbarWidth ?? layout.rightbarPreference(true)) - step,
        );
    }
  }

  function onFrameTransitionEnd(event: TransitionEvent) {
    if (
      event.target === event.currentTarget &&
      event.propertyName === 'grid-template-columns'
    ) {
      layout.animating = false;
    }
  }
</script>

<svelte:window
  onkeydown={(event) => {
    if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'b') {
      event.preventDefault();
      sidebar.toggle();
    }
  }}
/>

<div
  class="dokk-shell"
  {@attach observeFrame}
  style:grid-template-columns={gridTemplate}
  data-sidebar-collapsed={sidebarCollapsed || undefined}
  data-sidebar-drawer={drawer || undefined}
  data-rightbar-open={rightOpen || undefined}
  data-dragging={layout.dragging || undefined}
  data-animating={(layout.animating && !layout.dragging) || undefined}
  ontransitionend={onFrameTransitionEnd}
>
  {#if drawer}
    <button
      class="dokk-shell__mask"
      type="button"
      aria-label="Close sidebar"
      onclick={() => sidebar.closeMobile()}
    ></button>
  {/if}

  <div
    class="dokk-shell__sidebar"
    style:width={drawer ? `${drawerWidth}px` : undefined}
    inert={drawer && sidebarCollapsed ? true : undefined}
  >
    <Sidebar
      {chats}
      {activeChatId}
      collapsed={drawer ? false : sidebarCollapsed}
      width={sidebarWidth}
      {search}
      {drawer}
      mobileOpen={layout.drawerOpen}
      {onnewchat}
      {onselectchat}
      onsearch={handleSearch}
      {chatsLoading}
      {chatsError}
      {onretrychats}
      {userName}
      {onsignout}
      {onsettings}
      ontoggle={() => sidebar.toggle()}
      onclosemobile={() => sidebar.closeMobile()}
    />
  </div>

  <main class="dokk-shell__main" inert={layout.drawerOpen ? true : undefined}>
    {#if drawer && sidebarCollapsed}
      <div class="dokk-shell__menu-btn">
        <IconButton
          icon="menu"
          label="Open sidebar"
          variant="secondary"
          size="lg"
          onclick={() => {
            sidebar.setExpanded(true);
          }}
        />
      </div>
    {/if}
    {@render children?.()}
  </main>

  <div
    class="dokk-shell__right"
    inert={layout.drawerOpen ? true : undefined}
  >
    {@render right?.()}
  </div>

  {#if showSidebarHandle}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div
      class="dokk-shell__handle"
      style:left={`${cols.sidebar}px`}
      role="separator"
      aria-orientation="vertical"
      aria-label="Resize sidebar"
      aria-valuemin={layout.metrics.sidebarMin}
      aria-valuemax={layout.metrics.sidebarMax}
      aria-valuenow={Math.round(cols.sidebar)}
      tabindex="0"
      onpointerdown={(event) => onHandlePointerDown('sidebar', event)}
      onkeydown={(event) => onHandleKey('sidebar', event)}
    ></div>
  {/if}

  {#if showRightHandle}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div
      class="dokk-shell__handle"
      style:left={`${layout.viewportWidth - cols.rightbar}px`}
      role="separator"
      aria-orientation="vertical"
      aria-label="Resize files panel"
      aria-valuemin={layout.metrics.rightbarMin}
      aria-valuemax={Math.round(
        layout.viewportWidth * layout.metrics.rightbarMaxRatio,
      )}
      aria-valuenow={Math.round(cols.rightbar)}
      tabindex="0"
      onpointerdown={(event) => onHandlePointerDown('rightbar', event)}
      onkeydown={(event) => onHandleKey('rightbar', event)}
    ></div>
  {/if}
</div>

<style>
  .dokk-shell {
    position: relative;
    display: grid;
    grid-template-rows: minmax(0, 1fr);
    height: 100vh;
    width: 100vw;
    overflow: hidden;
    background: var(--dokk-semantic-background);
  }

  .dokk-shell[data-animating] {
    transition: grid-template-columns var(--dokk-motion-duration-medium)
      var(--dokk-motion-easing-inOut);
  }

  .dokk-shell[data-dragging] {
    transition: none;
  }

  .dokk-shell__sidebar {
    grid-column: 1;
    grid-row: 1;
    min-width: 0;
    overflow: hidden;
    background: var(--dokk-semantic-surface);
    border-right: var(--dokk-hairline-width) solid
      var(--dokk-semantic-surfaceContainerHigh);
  }

  .dokk-shell__main {
    grid-column: 2;
    grid-row: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    position: relative;
  }

  .dokk-shell__right {
    grid-column: 3;
    grid-row: 1;
    position: relative;
    min-width: 0;
    overflow: hidden;
  }

  .dokk-shell__menu-btn {
    display: flex;
    position: absolute;
    top: var(--dokk-spacing-sm);
    left: var(--dokk-spacing-sm);
    z-index: calc(var(--dokk-zIndex-sticky) - 1);
  }

  .dokk-shell__handle {
    position: absolute;
    top: 0;
    bottom: 0;
    width: var(--dokk-layout-frame-handleHit);
    margin-left: calc(var(--dokk-layout-frame-handleHit) / -2);
    cursor: col-resize;
    z-index: var(--dokk-zIndex-sticky);
    touch-action: none;
  }

  .dokk-shell[data-animating] .dokk-shell__handle {
    transition: left var(--dokk-motion-duration-medium)
      var(--dokk-motion-easing-inOut);
  }

  .dokk-shell[data-dragging] .dokk-shell__handle {
    transition: none;
  }

  .dokk-shell__handle:focus-visible {
    outline: var(--dokk-borderWidth-focusRing) solid
      var(--dokk-semantic-focusRing);
    outline-offset: calc(var(--dokk-borderWidth-focusRing) * -1);
  }

  .dokk-shell__mask {
    display: none;
  }

  .dokk-shell[data-sidebar-drawer] {
    overflow: clip;
  }

  .dokk-shell[data-sidebar-drawer] .dokk-shell__sidebar {
    position: absolute;
    inset: 0 auto 0 0;
    z-index: var(--dokk-zIndex-modal);
    border-right: none;
    transform: none;
    visibility: visible;
    transition: transform var(--dokk-motion-duration-medium)
      var(--dokk-motion-easing-inOut);
  }

  .dokk-shell[data-sidebar-drawer][data-sidebar-collapsed] .dokk-shell__sidebar {
    transform: translateX(-100%);
    visibility: hidden;
    transition:
      transform var(--dokk-motion-duration-medium) var(--dokk-motion-easing-inOut),
      visibility 0s linear var(--dokk-motion-duration-medium);
  }

  .dokk-shell[data-sidebar-drawer] .dokk-shell__mask {
    display: block;
    position: absolute;
    inset: 0;
    z-index: var(--dokk-zIndex-overlay);
    border: none;
    padding: 0;
    background: color-mix(
      in srgb,
      var(--dokk-color-neutral-1000) calc(var(--dokk-opacity-overlay) * 100%),
      transparent
    );
    opacity: 0;
    pointer-events: none;
    cursor: pointer;
    transition: opacity var(--dokk-motion-duration-medium)
      var(--dokk-motion-easing-inOut);
  }

  .dokk-shell[data-sidebar-drawer]:not([data-sidebar-collapsed])
    .dokk-shell__mask {
    opacity: 1;
    pointer-events: auto;
  }

  .dokk-shell[data-sidebar-drawer][data-rightbar-open] .dokk-shell__right {
    position: absolute;
    inset: 0;
    z-index: var(--dokk-zIndex-overlay);
  }

  @media (prefers-reduced-motion: reduce) {
    .dokk-shell[data-animating],
    .dokk-shell[data-animating] .dokk-shell__handle,
    .dokk-shell[data-sidebar-drawer] .dokk-shell__sidebar,
    .dokk-shell[data-sidebar-drawer][data-sidebar-collapsed]
      .dokk-shell__sidebar,
    .dokk-shell[data-sidebar-drawer] .dokk-shell__mask {
      transition: none;
    }
  }
</style>
