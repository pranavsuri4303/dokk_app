<script lang="ts">
  import Button from '$components/atoms/Button.svelte';
  import Input from '$components/atoms/Input.svelte';
  import Card from '$components/atoms/Card.svelte';
  import Badge from '$components/atoms/Badge.svelte';
  import Avatar from '$components/atoms/Avatar.svelte';
  import Icon from '$components/atoms/Icon.svelte';
  import Divider from '$components/atoms/Divider.svelte';
  import Spinner from '$components/atoms/Spinner.svelte';
  import EmptyState from '$components/molecules/EmptyState.svelte';
  import ChatBubble from '$components/molecules/ChatBubble.svelte';

  let inputValue = $state('');
</script>

<div class="demo">
  <header class="demo__header">
    <h1 class="demo__title">Dokk Web — Component Showcase</h1>
    <p class="demo__subtitle">All components consume Dokk design tokens exclusively</p>
  </header>

  <section class="demo__section">
    <h2 class="demo__section-title">Buttons</h2>
    <div class="demo__row">
      <Button variant="primary">Primary</Button>
      <Button variant="secondary">Secondary</Button>
      <Button variant="ghost">Ghost</Button>
      <Button variant="destructive">Destructive</Button>
    </div>
    <div class="demo__row">
      <Button variant="primary" disabled>Disabled</Button>
      <Button variant="secondary" disabled>Disabled</Button>
      <Button variant="ghost" disabled>Disabled</Button>
      <Button variant="primary" loading>Loading</Button>
    </div>
  </section>

  <Divider />

  <section class="demo__section">
    <h2 class="demo__section-title">Input</h2>
    <div class="demo__row" style="max-width: 320px;">
      <Input bind:value={inputValue} placeholder="Type something..." />
    </div>
  </section>

  <Divider />

  <section class="demo__section">
    <h2 class="demo__section-title">Badges</h2>
    <div class="demo__row">
      <Badge>Default</Badge>
      <Badge variant="success">Success</Badge>
      <Badge variant="warning">Warning</Badge>
      <Badge variant="danger">Danger</Badge>
      <Badge variant="info">Info</Badge>
    </div>
  </section>

  <Divider />

  <section class="demo__section">
    <h2 class="demo__section-title">Avatar</h2>
    <div class="demo__row">
      <Avatar initials="DK" size="sm" />
      <Avatar initials="DK" size="md" />
      <Avatar initials="DK" size="lg" />
      <Avatar initials="DK" size="xl" />
      <Avatar initials="US" size="md" online />
    </div>
  </section>

  <Divider />

  <section class="demo__section">
    <h2 class="demo__section-title">Icons</h2>
    <div class="demo__row">
      <Icon name="plus" size="sm" />
      <Icon name="search" size="md" />
      <Icon name="chat" size="lg" />
      <Icon name="settings" size="xl" />
      <Icon name="check" size="md" />
      <Icon name="alert" size="md" />
      <Icon name="x" size="md" />
    </div>
  </section>

  <Divider />

  <section class="demo__section">
    <h2 class="demo__section-title">Spinner</h2>
    <div class="demo__row">
      <Spinner size="sm" />
      <Spinner size="md" />
      <Spinner size="lg" />
    </div>
  </section>

  <Divider />

  <section class="demo__section">
    <h2 class="demo__section-title">Card</h2>
    <div class="demo__row">
      <Card>
        <h3 style="margin: 0 0 8px 0; font: var(--dokk-style-headline);">Card Title</h3>
        <p style="margin: 0; color: var(--dokk-semantic-onSurfaceSecondary);">This card uses token-driven colors and elevation.</p>
      </Card>
    </div>
  </section>

  <Divider />

  <section class="demo__section">
    <h2 class="demo__section-title">Chat Bubbles</h2>
    <div class="demo__col" style="gap: 12px;">
      <ChatBubble role="user">Hello, how can I help?</ChatBubble>
      <ChatBubble role="assistant">I need some help with the project.</ChatBubble>
      <ChatBubble role="tool">Running: cargo build --release</ChatBubble>
      <ChatBubble role="citation">Source: docs/architecture.md lines 24-30</ChatBubble>
    </div>
  </section>

  <Divider />

  <section class="demo__section">
    <h2 class="demo__section-title">Empty State</h2>
    <EmptyState
      title="No conversations yet"
      description="Start a new chat to begin working with Dokk."
      actionLabel="New Chat"
    />
  </section>
</div>

<style>
  .demo {
    padding: var(--dokk-spacing-xxl) var(--dokk-spacing-xl);
    max-width: 800px;
    margin: 0 auto;
  }

  .demo__header {
    margin-bottom: var(--dokk-spacing-xxl);
  }

  .demo__title {
    font: var(--dokk-style-title);
    color: var(--dokk-semantic-onSurface);
    margin: 0 0 var(--dokk-spacing-xs) 0;
  }

  .demo__subtitle {
    font: var(--dokk-style-body);
    color: var(--dokk-semantic-onSurfaceMuted);
    margin: 0;
  }

  .demo__section {
    padding: var(--dokk-spacing-xl) 0;
  }

  .demo__section-title {
    font: var(--dokk-style-headline);
    color: var(--dokk-semantic-onSurface);
    margin: 0 0 var(--dokk-spacing-lg) 0;
  }

  .demo__row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--dokk-spacing-md);
  }

  .demo__col {
    display: flex;
    flex-direction: column;
  }
</style>