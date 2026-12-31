<script lang="ts">
    type SettingsSection = {
        id: string;
        label: string;
    };

    let {
        sections = [],
        section = "",
        onselect,
    }: {
        sections?: SettingsSection[];
        section?: string;
        onselect?: (id: string) => void;
    } = $props();

    function selectSectionByIndex(index: number) {
        const item = sections[index];
        if (!item) return;
        onselect?.(item.id);
    }

    function onNavKeydown(event: KeyboardEvent, index: number) {
        if (event.key === "ArrowDown") {
            event.preventDefault();
            selectSectionByIndex((index + 1) % sections.length);
        } else if (event.key === "ArrowUp") {
            event.preventDefault();
            selectSectionByIndex(
                (index - 1 + sections.length) % sections.length,
            );
        } else if (event.key === "Home") {
            event.preventDefault();
            selectSectionByIndex(0);
        } else if (event.key === "End") {
            event.preventDefault();
            selectSectionByIndex(sections.length - 1);
        }
    }
</script>

<nav class="settings-nav" aria-label="Settings sections">
    <p class="settings-nav__title">Settings</p>
    <ul class="settings-nav__list" role="tablist">
        {#each sections as item, index (item.id)}
            <li>
                <button
                    type="button"
                    id={`settings-nav-${item.id}`}
                    class="settings-nav__item"
                    role="tab"
                    aria-selected={section === item.id}
                    aria-controls={`settings-panel-${item.id}`}
                    tabindex={section === item.id ? 0 : -1}
                    data-active={section === item.id}
                    onclick={() => onselect?.(item.id)}
                    onkeydown={(event) => onNavKeydown(event, index)}
                >
                    {item.label}
                </button>
            </li>
        {/each}
    </ul>
</nav>

<style>
    .settings-nav {
        display: flex;
        flex-direction: column;
        gap: var(--dokk-spacing-sm);
        min-height: 0;
        padding: var(--dokk-spacing-snug) var(--dokk-spacing-md) 0;
        border-radius: var(--dokk-radius-lg);
        background: transparent;
    }

    .settings-nav__title {
        margin: 0;
        padding: var(--dokk-spacing-xlTight) var(--dokk-spacing-md)
            var(--dokk-spacing-sm) var(--dokk-spacing-xl);
        font-family: var(--dokk-font-family-system);
        font-size: var(--dokk-font-size-bodyLarge);
        font-weight: var(--dokk-font-weight-medium);
        line-height: var(--dokk-lineHeight-body);
        color: var(--dokk-semantic-onSurface);
    }

    .settings-nav__list {
        list-style: none;
        margin: 0;
        padding: 0;
        display: flex;
        flex-direction: column;
        gap: var(--dokk-spacing-xs);
    }

    .settings-nav__item {
        display: flex;
        align-items: center;
        width: 100%;
        height: var(--dokk-layout-settings-navItemHeight);
        padding: var(--dokk-spacing-sm) var(--dokk-spacing-lg)
            var(--dokk-spacing-sm) var(--dokk-spacing-md);
        border: none;
        border-radius: var(--dokk-radius-lg);
        background: transparent;
        color: var(--dokk-semantic-onSurfaceSecondary);
        font: var(--dokk-style-body);
        text-align: left;
        cursor: pointer;
    }

    .settings-nav__item:hover {
        background: var(--dokk-semantic-surfaceContainerHigh);
        color: var(--dokk-semantic-onSurface);
    }

    .settings-nav__item[data-active="true"] {
        background: var(--dokk-semantic-surfaceRaised);
        color: var(--dokk-semantic-onSurface);
        font: var(--dokk-style-bodyStrong);
    }

    .settings-nav__item:focus-visible {
        outline: var(--dokk-borderWidth-focusRing) solid
            var(--dokk-semantic-focusRing);
        outline-offset: calc(var(--dokk-borderWidth-focusRing) * -1);
    }

    @media (max-width: 767px) {
        .settings-nav__list {
            flex-direction: row;
            overflow-x: auto;
        }

        .settings-nav__item {
            flex-shrink: 0;
            width: auto;
        }
    }
</style>
