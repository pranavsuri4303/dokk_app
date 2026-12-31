<script lang="ts">
    let {
        mode = "signIn",
        disabled = false,
        onmodechange,
    }: {
        mode?: "signIn" | "signUp";
        disabled?: boolean;
        onmodechange?: (mode: "signIn" | "signUp") => void;
    } = $props();
</script>

<div class="dokk-signin-modes" role="group" aria-label="Authentication mode">
    <button
        type="button"
        class="dokk-signin-modes__mode"
        aria-pressed={mode === "signIn"}
        {disabled}
        onclick={() => onmodechange?.("signIn")}
    >
        Sign in
    </button>
    <button
        type="button"
        class="dokk-signin-modes__mode"
        aria-pressed={mode === "signUp"}
        {disabled}
        onclick={() => onmodechange?.("signUp")}
    >
        Sign up
    </button>
</div>

<style>
    .dokk-signin-modes {
        display: flex;
        gap: var(--dokk-spacing-xs);
        width: 100%;
        padding: var(--dokk-spacing-xs);
        border-radius: var(--dokk-radius-md);
        background: var(--dokk-semantic-surfaceContainerHigh);
    }

    .dokk-signin-modes__mode {
        flex: 1;
        height: var(--dokk-controlSize-md-height);
        border: none;
        border-radius: var(--dokk-radius-sm);
        background: transparent;
        color: var(--dokk-semantic-onSurfaceSecondary);
        font: var(--dokk-style-bodyStrong);
        cursor: pointer;
    }

    .dokk-signin-modes__mode[aria-pressed="true"] {
        background: var(--dokk-comp-button-primary-bg);
        color: var(--dokk-comp-button-primary-fg);
    }

    .dokk-signin-modes__mode:disabled {
        cursor: not-allowed;
        opacity: var(--dokk-opacity-disabled);
    }

    .dokk-signin-modes__mode:focus-visible {
        outline: var(--dokk-borderWidth-focusRing) solid
            var(--dokk-semantic-focusRing);
        outline-offset: calc(var(--dokk-borderWidth-focusRing) * -1);
    }
</style>
