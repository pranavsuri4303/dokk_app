<script lang="ts">
    import { onMount } from "svelte";
    import "../app.css";
    import { theme } from "$lib/stores/theme.svelte";
    import { preferences } from "$lib/stores/preferences.svelte";
    import { installHairlineWidth } from "$lib/theme/hairline";

    let { children } = $props();

    onMount(() => {
        theme.hydrate();
        preferences.hydrate();
        return installHairlineWidth();
    });
</script>

{@render children?.()}
