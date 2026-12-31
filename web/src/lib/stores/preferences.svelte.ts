export const SETTINGS_SECTIONS = [
    {
        id: "appearance",
        label: "Appearance",
        description: "Theme and display density for this device.",
    },
    {
        id: "providers",
        label: "Providers",
        description: "Connect model providers and add their models to Dokk.",
    },
] as const;

export type SettingsSectionId = (typeof SETTINGS_SECTIONS)[number]["id"];

export type DensityId = "compact" | "comfortable";

const DENSITY_STORAGE_KEY = "dokk.density";
const DEFAULT_DENSITY: DensityId = "comfortable";

function isSectionId(value: string): value is SettingsSectionId {
    return SETTINGS_SECTIONS.some((section) => section.id === value);
}

function isDensityId(value: string | null): value is DensityId {
    return value === "compact" || value === "comfortable";
}

function parseSettingsHash(hash: string): {
    open: boolean;
    section: SettingsSectionId;
} {
    const body = hash.startsWith("#") ? hash.slice(1) : hash;
    if (body === "settings") {
        return { open: true, section: "appearance" };
    }
    const match = /^settings\/([a-z]+)$/.exec(body);
    if (!match) return { open: false, section: "appearance" };
    const section = match[1];
    if (!isSectionId(section)) {
        return { open: true, section: "appearance" };
    }
    return { open: true, section };
}

class PreferencesStore {
    settingsOpen = $state(false);
    section = $state<SettingsSectionId>("appearance");
    density = $state<DensityId>(DEFAULT_DENSITY);

    private hashListener: (() => void) | null = null;

    get activeSection() {
        return (
            SETTINGS_SECTIONS.find((item) => item.id === this.section) ??
            SETTINGS_SECTIONS[0]
        );
    }

    applyDensity(id: DensityId) {
        this.density = id;
        if (typeof document === "undefined") return;
        document.documentElement.dataset.dokkDensity = id;
        try {
            localStorage.setItem(DENSITY_STORAGE_KEY, id);
        } catch {
            /* private mode */
        }
    }

    hydrate() {
        if (typeof document === "undefined") return;
        let next: DensityId = DEFAULT_DENSITY;
        try {
            const stored = localStorage.getItem(DENSITY_STORAGE_KEY);
            if (isDensityId(stored)) next = stored;
        } catch {
            /* private mode */
        }
        this.applyDensity(next);

        const fromHash = parseSettingsHash(window.location.hash);
        if (fromHash.open) {
            this.settingsOpen = true;
            this.section = fromHash.section;
        }
    }

    mountHashSync() {
        if (typeof window === "undefined" || this.hashListener) return;
        this.hashListener = () => {
            const parsed = parseSettingsHash(window.location.hash);
            if (parsed.open) {
                this.settingsOpen = true;
                this.section = parsed.section;
                return;
            }
            if (this.settingsOpen) this.settingsOpen = false;
        };
        window.addEventListener("hashchange", this.hashListener);
    }

    unmountHashSync() {
        if (typeof window === "undefined" || !this.hashListener) return;
        window.removeEventListener("hashchange", this.hashListener);
        this.hashListener = null;
    }

    openSettings(section: SettingsSectionId = "appearance") {
        this.settingsOpen = true;
        this.section = section;
        this.writeHash();
    }

    closeSettings() {
        this.settingsOpen = false;
        this.clearSettingsHash();
    }

    selectSection(section: SettingsSectionId) {
        this.section = section;
        this.writeHash();
    }

    private writeHash() {
        if (typeof window === "undefined") return;
        const next =
            this.section === "appearance"
                ? "#settings"
                : `#settings/${this.section}`;
        if (window.location.hash !== next) {
            window.history.replaceState(null, "", next);
        }
    }

    private clearSettingsHash() {
        if (typeof window === "undefined") return;
        if (!window.location.hash.startsWith("#settings")) return;
        const url = `${window.location.pathname}${window.location.search}`;
        window.history.replaceState(null, "", url);
    }
}

export const preferences = new PreferencesStore();
