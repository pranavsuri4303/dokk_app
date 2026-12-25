<script lang="ts">
  import Alert from '$components/atoms/Alert.svelte';
  import Avatar from '$components/atoms/Avatar.svelte';
  import Badge from '$components/atoms/Badge.svelte';
  import Button from '$components/atoms/Button.svelte';
  import Card from '$components/atoms/Card.svelte';
  import Checkbox from '$components/atoms/Checkbox.svelte';
  import Code from '$components/atoms/Code.svelte';
  import Divider from '$components/atoms/Divider.svelte';
  import Icon from '$components/atoms/Icon.svelte';
  import IconButton from '$components/atoms/IconButton.svelte';
  import Input from '$components/atoms/Input.svelte';
  import Kbd from '$components/atoms/Kbd.svelte';
  import Label from '$components/atoms/Label.svelte';
  import Link from '$components/atoms/Link.svelte';
  import Progress from '$components/atoms/Progress.svelte';
  import Skeleton from '$components/atoms/Skeleton.svelte';
  import Slider from '$components/atoms/Slider.svelte';
  import Spinner from '$components/atoms/Spinner.svelte';
  import Switch from '$components/atoms/Switch.svelte';
  import Textarea from '$components/atoms/Textarea.svelte';
  import Toggle from '$components/atoms/Toggle.svelte';
  import ChatBubble from '$components/molecules/ChatBubble.svelte';
  import Composer from '$components/molecules/Composer.svelte';
  import Dialog from '$components/molecules/Dialog.svelte';
  import DropdownMenu from '$components/molecules/DropdownMenu.svelte';
  import EmptyState from '$components/molecules/EmptyState.svelte';
  import RadioGroup from '$components/molecules/RadioGroup.svelte';
  import SearchField from '$components/molecules/SearchField.svelte';
  import Select from '$components/molecules/Select.svelte';
  import SidebarItem from '$components/molecules/SidebarItem.svelte';
  import Tabs from '$components/molecules/Tabs.svelte';
  import ThemeSwitch from '$components/molecules/ThemeSwitch.svelte';
  import Tooltip from '$components/molecules/Tooltip.svelte';

  const buttonVariants = [
    'primary',
    'secondary',
    'ghost',
    'destructive'
  ] as const;
  const buttonSizes = ['xs', 'sm', 'md', 'lg'] as const;
  const iconTones = [
    'default',
    'muted',
    'accent',
    'danger',
    'success',
    'warning'
  ] as const;
  const iconSizes = ['sm', 'md', 'lg', 'xl'] as const;
  const badgeVariants = [
    'default',
    'success',
    'warning',
    'danger',
    'info'
  ] as const;

  const sections = [
    {
      id: 'buttons',
      label: 'Buttons',
      keys: 'button primary ghost loading'
    },
    {
      id: 'icons',
      label: 'Icons',
      keys: 'icon iconbutton clickable ghost circle send'
    },
    { id: 'fields', label: 'Fields', keys: 'input textarea select search' },
    {
      id: 'choices',
      label: 'Choices',
      keys: 'checkbox switch toggle radio slider'
    },
    { id: 'type', label: 'Type', keys: 'kbd code link label badge' },
    {
      id: 'feedback',
      label: 'Feedback',
      keys: 'alert progress skeleton spinner avatar'
    },
    {
      id: 'overlays',
      label: 'Overlays',
      keys: 'dialog dropdown tooltip tabs'
    },
    { id: 'sidebar', label: 'Sidebar', keys: 'settings divider' },
    { id: 'chat', label: 'Chat', keys: 'bubble composer stream' }
  ] as const;

  let filter = $state('');
  let inputValue = $state('Editable');
  let searchValue = $state('');
  let floatSearchValue = $state('');
  let textareaValue = $state('Notes');
  let checked = $state(true);
  let switched = $state(true);
  let pressed = $state(false);
  let radioValue = $state('flash');
  let sliderValue = $state(42);
  let selectValue = $state('flash');
  let tabValue = $state('thread');
  let dialogOpen = $state(false);
  let menuChoice = $state('None');
  let clickCount = $state(0);
  let iconClickCount = $state(0);
  let panelOpen = $state(true);
  let composerLog = $state('Send a gallery message to preview the composer.');
  let streamText = $state('Streaming');
  let streaming = $state(false);

  const selectOptions = [
    { value: 'flash', label: 'qwen3.8-flash' },
    { value: 'max', label: 'qwen4-max' },
    { value: 'pro', label: 'deepseek-v4-pro' }
  ];

  const radioOptions = [
    { value: 'flash', label: 'Fast' },
    { value: 'max', label: 'Heavy' },
    { value: 'local', label: 'Local', disabled: true }
  ];

  const query = $derived(filter.trim().toLowerCase());

  function visible(id: string) {
    if (!query) return true;
    const section = sections.find((item) => item.id === id);
    if (!section) return false;
    return `${section.label} ${section.keys}`.toLowerCase().includes(query);
  }

  function startStream() {
    streaming = true;
    streamText = '';
    const full = 'Assistant replies sit on the canvas, not in a bubble.';
    let i = 0;
    const timer = setInterval(() => {
      i += 1;
      streamText = full.slice(0, i);
      if (i >= full.length) {
        streaming = false;
        clearInterval(timer);
      }
    }, 28);
  }
</script>

<svelte:head>
  <title>Dokk gallery</title>
</svelte:head>

<div class="gallery">
  <header class="gallery__header">
    <div>
      <p class="gallery__kicker">Visual approval</p>
      <h1 class="gallery__title">Components and variants</h1>
    </div>
    <ThemeSwitch />
  </header>

  <div class="gallery__body">
    <nav class="gallery__nav" aria-label="Gallery sections">
      <SearchField
        bind:value={filter}
        placeholder="Filter atoms"
        ariaLabel="Filter gallery"
      />
      {#each sections as section (section.id)}
        {#if visible(section.id)}
          <a class="gallery__nav-link" href={`#gallery-${section.id}`}>
            {section.label}
          </a>
        {/if}
      {/each}
    </nav>

    <div class="gallery__main">
      {#if visible('buttons')}
        <section class="gallery__section" aria-labelledby="gallery-buttons">
          <h2 id="gallery-buttons">Buttons</h2>
          {#each buttonVariants as variant (variant)}
            <div class="gallery__row">
              {#each buttonSizes as size (size)}
                <Button {variant} {size}>{variant} {size}</Button>
              {/each}
              <Button {variant} disabled>Disabled</Button>
              <Button {variant} loading>Loading</Button>
            </div>
          {/each}
          <div class="gallery__row">
            <Button onclick={() => (clickCount += 1)}
              >Clicked {clickCount}</Button
            >
            <Button variant="secondary">
              <Icon name="plus" size="sm" />
              New chat
            </Button>
            <span class="gallery__muted">Live click target</span>
          </div>
        </section>
      {/if}

      {#if visible('icons')}
        <section class="gallery__section" aria-labelledby="gallery-icons">
          <h2 id="gallery-icons">Icons</h2>
          <div class="gallery__row">
            {#each iconTones as tone (tone)}
              <span class="gallery__icon-sample">
                <Icon name="sparkles" size="md" {tone} />
                {tone}
              </span>
            {/each}
          </div>
          <div class="gallery__row">
            {#each iconSizes as size (size)}
              <Icon name="search" {size} tone="muted" />
            {/each}
          </div>
          <div class="gallery__row">
            {#each buttonVariants as variant (variant)}
              {#each buttonSizes as size (size)}
                <IconButton
                  icon="plus"
                  label={`${variant} ${size}`}
                  {variant}
                  {size}
                />
              {/each}
              <IconButton
                icon="plus"
                label={`${variant} disabled`}
                {variant}
                disabled
              />
              <IconButton
                icon="plus"
                label={`${variant} loading`}
                {variant}
                loading
              />
            {/each}
          </div>
          <div class="gallery__row">
            <IconButton icon="arrowLeft" label="Back" />
            <IconButton icon="arrowRight" label="Forward" />
            <IconButton icon="search" label="Search" />
            <IconButton icon="more" label="More" />
            <IconButton
              icon="panelLeft"
              label="Toggle panel"
              pressed={panelOpen}
              onclick={() => (panelOpen = !panelOpen)}
            />
            <IconButton
              icon="copy"
              label="Copy"
              onclick={() => (iconClickCount += 1)}
            />
            <IconButton
              icon="send"
              label="Send"
              variant="primary"
              size="lg"
              shape="circle"
            />
            <IconButton icon="mic" label="Voice" size="lg" shape="circle" />
            <span class="gallery__muted">
              Clicks: {iconClickCount} · Panel: {panelOpen ? 'open' : 'closed'}
            </span>
          </div>
        </section>
      {/if}

      {#if visible('fields')}
        <section class="gallery__section" aria-labelledby="gallery-fields">
          <h2 id="gallery-fields">Fields</h2>
          <div class="gallery__grid">
            <Input id="gallery-input" label="Input" bind:value={inputValue} />
            <Input
              id="gallery-empty"
              label="Title"
              placeholder="Name this chat"
            />
            <Input id="gallery-invalid" label="Invalid" value="Bad" invalid />
            <Input
              id="gallery-disabled"
              label="Disabled"
              value="Locked"
              disabled
            />
            <SearchField
              bind:value={searchValue}
              placeholder="Search"
              ariaLabel="Search gallery"
            />
            <SearchField
              bind:value={floatSearchValue}
              variant="float"
              label="Search"
              placeholder="Find a chat"
              ariaLabel="Search with floating label"
            />
            <Textarea
              id="gallery-notes"
              label="Notes"
              bind:value={textareaValue}
            />
            <Select
              bind:value={selectValue}
              options={selectOptions}
              ariaLabel="Model"
            />
          </div>
          <p class="gallery__muted">
            Input: {inputValue || 'empty'} · Search: {searchValue || 'empty'} · Model:
            {selectValue}
          </p>
        </section>
      {/if}

      {#if visible('choices')}
        <section class="gallery__section" aria-labelledby="gallery-choices">
          <h2 id="gallery-choices">Choices</h2>
          <div class="gallery__row">
            <Checkbox bind:checked label="Checkbox" />
            <Checkbox checked={false} disabled label="Disabled" />
            <Switch bind:checked={switched} label="Switch" />
            <Toggle bind:pressed>Toggle</Toggle>
          </div>
          <RadioGroup
            bind:value={radioValue}
            options={radioOptions}
            ariaLabel="Model class"
          />
          <Label>Slider {sliderValue}</Label>
          <Slider bind:value={sliderValue} ariaLabel="Gallery slider" />
          <Slider value={20} disabled ariaLabel="Disabled slider" />
          <p class="gallery__muted">
            Checked: {checked} · Switch: {switched} · Toggle: {pressed}
            · Radio: {radioValue}
          </p>
        </section>
      {/if}

      {#if visible('type')}
        <section class="gallery__section" aria-labelledby="gallery-type">
          <h2 id="gallery-type">Type</h2>
          <div class="gallery__row">
            {#each badgeVariants as variant (variant)}
              <Badge {variant}>{variant}</Badge>
            {/each}
          </div>
          <div class="gallery__row">
            <Kbd>⌘</Kbd>
            <Kbd>K</Kbd>
            <Code>tokens.json</Code>
            <Link href="#gallery-type">Jump to type</Link>
            <Link href="https://lucide.dev" external>Lucide</Link>
          </div>
        </section>
      {/if}

      {#if visible('feedback')}
        <section class="gallery__section" aria-labelledby="gallery-feedback">
          <h2 id="gallery-feedback">Feedback</h2>
          <div class="gallery__row">
            <Avatar initials="PS" />
            <Avatar initials="DK" online />
            <Avatar />
            <Spinner size="sm" />
            <Spinner />
            <Spinner size="lg" />
          </div>
          <Progress value={sliderValue} ariaLabel="Gallery progress" />
          <div class="gallery__stack">
            <Skeleton width="40%" />
            <Skeleton />
            <Skeleton width="72%" />
          </div>
          <Alert variant="info" title="Info">Quiet status for the thread.</Alert
          >
          <Alert variant="danger" title="Error"
            >Could not load this conversation.</Alert
          >
          <EmptyState
            icon="chat"
            title="Start a conversation"
            description="Send a message below. Tools, retrieval, and subagents run on the server."
          />
        </section>
      {/if}

      {#if visible('overlays')}
        <section class="gallery__section" aria-labelledby="gallery-overlays">
          <h2 id="gallery-overlays">Overlays</h2>
          <div class="gallery__row">
            <Dialog
              bind:open={dialogOpen}
              title="Rename chat"
              description="This stays in the current workspace."
              triggerLabel="Open dialog"
            >
              <Input value="Design review" label="Chat title" />
            </Dialog>
            <DropdownMenu
              label="Actions"
              items={[
                { id: 'rename', label: 'Rename' },
                { id: 'pin', label: 'Pin' },
                { id: 'delete', label: 'Delete' }
              ]}
              onselect={(id) => (menuChoice = id)}
            />
            <Tooltip text="Copy message">
              <IconButton icon="copy" label="Copy message" />
            </Tooltip>
            <span class="gallery__muted">Menu: {menuChoice}</span>
          </div>
          <Tabs
            bind:value={tabValue}
            tabs={[
              { value: 'thread', label: 'Thread' },
              { value: 'sources', label: 'Sources' },
              { value: 'tools', label: 'Tools' }
            ]}
          >
            {#snippet children(id)}
              <p>Active tab: {id}</p>
            {/snippet}
          </Tabs>
        </section>
      {/if}

      {#if visible('sidebar')}
        <section class="gallery__section" aria-labelledby="gallery-sidebar">
          <h2 id="gallery-sidebar">Sidebar</h2>
          <Card>
            <div class="gallery__sidebar">
              <SidebarItem label="New chat" icon="plus" />
              <SidebarItem label="Design review" icon="chat" active />
              <SidebarItem label="Muted" icon="chat" muted />
              <Divider />
              <SidebarItem label="Settings" icon="settings" muted />
            </div>
          </Card>
        </section>
      {/if}

      {#if visible('chat')}
        <section class="gallery__section" aria-labelledby="gallery-chat">
          <h2 id="gallery-chat">Chat thread</h2>
          <div class="gallery__thread">
            <ChatBubble role="user">Make the thread feel like Grok.</ChatBubble>
            <ChatBubble role="assistant">
              Assistant replies sit on the canvas. User turns stay in a compact
              chip. Tool and source rows stay quiet.
            </ChatBubble>
            <ChatBubble role="tool">search_docs · 3 hits</ChatBubble>
            <ChatBubble role="citation">tokens.json · semantic.dark</ChatBubble>
            <ChatBubble role="assistant">
              {#if streamText}
                {streamText}{#if streaming}<span class="gallery__caret"
                  ></span>{/if}
              {:else}
                <span class="gallery__thinking">
                  <Spinner size="sm" />
                  Thinking…
                </span>
              {/if}
            </ChatBubble>
          </div>
          <div class="gallery__row">
            <Button variant="secondary" size="sm" onclick={startStream}>
              Play stream
            </Button>
          </div>
          <Composer
            onsend={(text) => (composerLog = text)}
            onstop={() => undefined}
          />
          <p class="gallery__muted">{composerLog}</p>
        </section>
      {/if}
    </div>
  </div>
</div>

<style>
  .gallery {
    min-height: 100vh;
    padding: var(--dokk-spacing-xl);
    background: var(--dokk-semantic-background);
    color: var(--dokk-semantic-onSurface);
  }

  .gallery__header {
    position: sticky;
    top: 0;
    z-index: var(--dokk-zIndex-sticky);
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: var(--dokk-spacing-lg);
    margin-bottom: var(--dokk-spacing-xl);
    padding-bottom: var(--dokk-spacing-md);
    flex-wrap: wrap;
    background: var(--dokk-semantic-background);
  }

  .gallery__kicker {
    margin: 0 0 var(--dokk-spacing-xs);
    font: var(--dokk-style-caption);
    color: var(--dokk-semantic-onSurfaceMuted);
  }

  .gallery__title {
    margin: 0;
    font: var(--dokk-style-title);
  }

  .gallery__body {
    display: grid;
    grid-template-columns: 180px minmax(0, 1fr);
    gap: var(--dokk-spacing-xl);
    align-items: start;
  }

  .gallery__nav {
    position: sticky;
    top: 88px;
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-xs);
  }

  .gallery__nav-link {
    padding: var(--dokk-spacing-xs) var(--dokk-spacing-sm);
    border-radius: var(--dokk-radius-md);
    color: var(--dokk-semantic-onSurfaceSecondary);
    font: var(--dokk-style-caption);
    text-decoration: none;
  }

  .gallery__nav-link:hover {
    background: var(--dokk-semantic-surfaceContainerHigh);
    color: var(--dokk-semantic-onSurface);
  }

  .gallery__main {
    min-width: 0;
  }

  .gallery__section {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-md);
    margin-bottom: var(--dokk-spacing-xxl);
    max-width: 960px;
    scroll-margin-top: 96px;
  }

  .gallery__section h2 {
    margin: 0;
    font: var(--dokk-style-headline);
  }

  .gallery__row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--dokk-spacing-sm);
  }

  .gallery__grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: var(--dokk-spacing-md);
  }

  .gallery__stack,
  .gallery__sidebar {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-xs);
  }

  .gallery__thread {
    display: flex;
    flex-direction: column;
    gap: var(--dokk-spacing-lg);
    max-width: var(--dokk-layout-content-maxWidth);
    padding: var(--dokk-spacing-lg);
    border-radius: var(--dokk-radius-lg);
    background: var(--dokk-semantic-surface);
    border: var(--dokk-borderWidth-thin) solid
      var(--dokk-semantic-surfaceContainerHigh);
  }

  .gallery__icon-sample {
    display: inline-flex;
    align-items: center;
    gap: var(--dokk-spacing-xs);
    font: var(--dokk-style-caption);
    color: var(--dokk-semantic-onSurfaceMuted);
  }

  .gallery__muted,
  .gallery__thinking {
    font: var(--dokk-style-caption);
    color: var(--dokk-semantic-onSurfaceMuted);
  }

  .gallery__thinking {
    display: inline-flex;
    align-items: center;
    gap: var(--dokk-spacing-sm);
  }

  .gallery__caret {
    display: inline-block;
    width: 7px;
    height: 1em;
    margin-left: 2px;
    background: var(--dokk-semantic-onSurface);
    animation: gallery-caret 1s steps(1) infinite;
    vertical-align: text-bottom;
  }

  @keyframes gallery-caret {
    50% {
      opacity: 0;
    }
  }

  @media (max-width: 768px) {
    .gallery__body {
      grid-template-columns: 1fr;
    }

    .gallery__nav {
      position: static;
    }
  }
</style>
