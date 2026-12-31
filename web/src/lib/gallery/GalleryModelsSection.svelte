<script lang="ts">
    import Alert from "$components/atoms/Alert.svelte";
    import Skeleton from "$components/atoms/Skeleton.svelte";
    import EmptyState from "$components/molecules/EmptyState.svelte";
    import ModelPicker from "$components/molecules/ModelPicker.svelte";
    import GallerySection from "./GallerySection.svelte";
    import { GALLERY_MODELS } from "./fixtures";

    let selectedModelId = $state("ollama:llama3");
    const selectedModelName = $derived(
        GALLERY_MODELS.find((model) => model.id === selectedModelId)?.name ??
            selectedModelId,
    );
</script>

<GallerySection id="models" title="Model picker">
    <div class="gallery__row">
        <ModelPicker
            value={selectedModelId}
            models={GALLERY_MODELS}
            ariaLabel={selectedModelName}
            onchange={(id) => (selectedModelId = id)}
        />
    </div>
    <p class="gallery__muted">Selected: {selectedModelId}</p>
    <h3 class="gallery__subhead">Single provider</h3>
    <div class="gallery__row">
        <ModelPicker
            value="ollama:llama3"
            models={GALLERY_MODELS.filter((model) =>
                model.id.startsWith("ollama:"),
            )}
            ariaLabel="Llama 3"
        />
    </div>
    <h3 class="gallery__subhead">No models in picker</h3>
    <div class="gallery__row">
        <ModelPicker
            value=""
            models={[]}
            placeholder="Model"
            ariaLabel="Model"
        />
    </div>
    <h3 class="gallery__subhead">Loading models</h3>
    <div class="gallery__stack" role="status" aria-label="Loading models">
        <Skeleton width="48%" />
        <Skeleton width="64%" />
        <Skeleton width="40%" />
        <span class="gallery__muted">Loading models</span>
    </div>
    <h3 class="gallery__subhead">Empty models</h3>
    <EmptyState
        icon="sparkles"
        title="No models"
        description="Add a provider to list models in the picker."
    />
    <h3 class="gallery__subhead">Models unavailable</h3>
    <Alert variant="danger" title="Models unavailable"
        >Could not load the model list.</Alert
    >
</GallerySection>
