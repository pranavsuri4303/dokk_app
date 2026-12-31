<script lang="ts">
    import ApprovalCard from "$components/molecules/ApprovalCard.svelte";
    import GallerySection from "./GallerySection.svelte";
    import { BUSY_APPROVAL, PENDING_APPROVAL } from "./fixtures";

    let approvalLog = $state("No decision yet.");
</script>

<GallerySection id="approvals" title="Approvals">
    <ApprovalCard
        approval={PENDING_APPROVAL}
        onallow={() => {
            approvalLog = "Allowed once.";
        }}
        onreject={() => {
            approvalLog = "Rejected.";
        }}
    />
    <p class="gallery__muted">{approvalLog}</p>
    <h3 class="gallery__subhead">Busy approval</h3>
    <ApprovalCard
        approval={BUSY_APPROVAL}
        busy
        onallow={() => undefined}
        onreject={() => undefined}
    />
</GallerySection>
