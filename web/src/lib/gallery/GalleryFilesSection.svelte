<script lang="ts">
  import Skeleton from '$components/atoms/Skeleton.svelte';
  import CodeViewer from '$components/files/CodeViewer.svelte';
  import GallerySection from './GallerySection.svelte';
  import { DIFF_PREVIEW_LINES, SOURCE_PREVIEW_LINES } from './fixtures';

  let sourceEof = $state(false);
  let sourceLoadingMore = $state(false);
  let sourceLines = $state(SOURCE_PREVIEW_LINES.slice(0, 3));

  function loadMoreSource() {
    sourceLoadingMore = true;
    sourceLines = SOURCE_PREVIEW_LINES.slice();
    sourceEof = true;
    sourceLoadingMore = false;
  }
</script>

<GallerySection id="files" title="File and code viewer">
  <h3 class="gallery__subhead">Source</h3>
  <div class="gallery__code">
    <CodeViewer
      lines={sourceLines}
      startLine={1}
      highlightLine={2}
      eof={sourceEof}
      loadingMore={sourceLoadingMore}
      onloadmore={loadMoreSource}
    />
  </div>
  <h3 class="gallery__subhead">Diff</h3>
  <div class="gallery__code">
    <CodeViewer lines={DIFF_PREVIEW_LINES} diff eof />
  </div>
  <h3 class="gallery__subhead">Empty file</h3>
  <div class="gallery__code">
    <CodeViewer lines={[]} eof />
  </div>
  <h3 class="gallery__subhead">Loading file</h3>
  <div class="gallery__stack" role="status" aria-label="Loading file">
    <Skeleton width="32%" />
    <Skeleton />
    <Skeleton width="88%" />
    <Skeleton width="64%" />
  </div>
  <h3 class="gallery__subhead">Loading more</h3>
  <div class="gallery__code">
    <CodeViewer
      lines={SOURCE_PREVIEW_LINES.slice(0, 2)}
      eof={false}
      loadingMore
    />
  </div>
</GallerySection>
