<script lang="ts">
    import Button from "../atoms/Button.svelte";
    import Input from "../atoms/Input.svelte";
    import Select from "../molecules/Select.svelte";
    import { PROVIDER_PRESETS, presetById } from "$lib/providers/catalog";

    let {
        editing = false,
        presetId = "openai",
        label = $bindable(""),
        url = $bindable(""),
        apiKey = $bindable(""),
        prefix = $bindable(""),
        formError = null,
        saving = false,
        hasKey = false,
        onpresetchange,
        onclearKey,
        oncancel,
        onsave,
    }: {
        editing?: boolean;
        presetId?: string;
        label?: string;
        url?: string;
        apiKey?: string;
        prefix?: string;
        formError?: string | null;
        saving?: boolean;
        hasKey?: boolean;
        onpresetchange?: (id: string) => void;
        onclearKey?: () => void;
        oncancel?: () => void;
        onsave?: () => void;
    } = $props();

    const isOllama = $derived(presetById(presetId)?.kind === "ollama");
    const presetOptions = PROVIDER_PRESETS.map((preset) => ({
        value: preset.id,
        label: preset.label,
    }));
</script>

<form
    class="providers-form"
    onsubmit={(event) => {
        event.preventDefault();
        onsave?.();
    }}
>
    <div class="providers-form__field">
        {#if editing}
            <p class="providers-form__readonly">
                {presetById(presetId)?.label ?? "Custom"} —
                <span class="providers-form__muted"
                    >kind is fixed after creation</span
                >
            </p>
        {:else}
            <Select
                value={presetId}
                options={presetOptions}
                placeholder="Provider"
                ariaLabel="Provider preset"
                onchange={(id) => onpresetchange?.(id)}
            />
        {/if}
    </div>

    <div class="providers-form__field">
        <Input
            bind:value={label}
            label="Label"
            placeholder="My OpenAI"
            ariaLabel="Label"
        />
        <p class="providers-form__hint">
            Optional display name for this connection.
        </p>
    </div>

    <div class="providers-form__field">
        <Input
            bind:value={url}
            label="Base URL"
            type="url"
            placeholder="https://api.example.com/v1"
            ariaLabel="Base URL"
        />
    </div>

    <div class="providers-form__field">
        <Input
            bind:value={apiKey}
            label={editing ? "API key (leave blank to keep)" : "API key"}
            type="password"
            placeholder={editing ? "Leave blank to keep" : "sk-…"}
            ariaLabel="API key"
            autocomplete="off"
        />
        <p class="providers-form__hint">
            {editing
                ? "Blank keeps the current key; typing rotates it. Use “Clear key” to remove it."
                : "Stored encrypted per user and never shown again."}
        </p>
    </div>

    {#if !isOllama}
        <div class="providers-form__field">
            <Input
                bind:value={prefix}
                label="Model prefix"
                placeholder="openai"
                ariaLabel="Model prefix"
            />
            <p class="providers-form__hint">
                Namespace used when adding discovered models, e.g.
                <code class="providers-form__code"
                    >{prefix || "openai"}:gpt-4o</code
                >.
            </p>
        </div>
    {/if}

    {#if formError}
        <div class="providers-form__error" role="alert">{formError}</div>
    {/if}

    {#if editing && hasKey}
        <div class="providers-form__field">
            <Button variant="ghost" size="sm" onclick={onclearKey}
                >Clear API key</Button
            >
        </div>
    {/if}

    <div class="providers-form__actions">
        <Button variant="secondary" onclick={oncancel}>Cancel</Button>
        <Button type="submit" variant="primary" loading={saving}>Save</Button>
    </div>
</form>

<style>
    .providers-form {
        display: flex;
        flex-direction: column;
        gap: var(--dokk-spacing-md);
    }

    .providers-form__field {
        display: flex;
        flex-direction: column;
        gap: var(--dokk-spacing-xs);
    }

    .providers-form__readonly {
        margin: 0;
        font: var(--dokk-style-bodyStrong);
        color: var(--dokk-semantic-onSurface);
    }

    .providers-form__muted {
        color: var(--dokk-semantic-onSurfaceMuted);
        font: var(--dokk-style-small);
    }

    .providers-form__hint {
        margin: 0;
        font: var(--dokk-style-small);
        color: var(--dokk-semantic-onSurfaceMuted);
    }

    .providers-form__code {
        font: var(--dokk-style-code);
        color: var(--dokk-semantic-onSurfaceSecondary);
    }

    .providers-form__error {
        padding: var(--dokk-spacing-sm) var(--dokk-spacing-md);
        border-radius: var(--dokk-radius-md);
        border-left: var(--dokk-borderWidth-thick) solid
            var(--dokk-color-danger-400);
        background: var(--dokk-semantic-surfaceContainerHigh);
        color: var(--dokk-semantic-onSurface);
        font: var(--dokk-style-body);
    }

    .providers-form__actions {
        display: flex;
        justify-content: flex-end;
        gap: var(--dokk-spacing-sm);
    }
</style>
