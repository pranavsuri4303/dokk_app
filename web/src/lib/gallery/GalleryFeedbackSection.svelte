<script lang="ts">
  import Alert from '$components/atoms/Alert.svelte';
  import Avatar from '$components/atoms/Avatar.svelte';
  import Progress from '$components/atoms/Progress.svelte';
  import Skeleton from '$components/atoms/Skeleton.svelte';
  import Spinner from '$components/atoms/Spinner.svelte';
  import EmptyState from '$components/molecules/EmptyState.svelte';
  import GallerySection from './GallerySection.svelte';
</script>

<GallerySection id="feedback" title="Feedback">
  <div class="gallery__row">
    <Avatar initials="PS" />
    <Avatar initials="DK" online />
    <Avatar />
    <Spinner size="sm" />
    <Spinner />
    <Spinner size="lg" />
  </div>
  <Progress value={42} ariaLabel="Gallery progress" />
  <div class="gallery__stack">
    <Skeleton width="40%" />
    <Skeleton />
    <Skeleton width="72%" />
  </div>
  <Alert variant="info" title="Info">Quiet status for the thread.</Alert>
  <Alert variant="danger" title="Error">Could not load this conversation.</Alert
  >
  <EmptyState
    icon="chat"
    title="Start a conversation"
    description="Send a message below. Tools, retrieval, and subagents run on the server."
  />
</GallerySection>
