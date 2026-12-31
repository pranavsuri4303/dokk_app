export const DARK_THEMES = [
    { id: "graphite", label: "Graphite" },
    { id: "zinc", label: "Zinc" },
    { id: "slate", label: "Slate" },
    { id: "ember", label: "Ember" },
    { id: "tide", label: "Tide" },
    { id: "forge", label: "Forge" },
    { id: "plum", label: "Plum" },
    { id: "harbor", label: "Harbor" },
    { id: "ink", label: "Ink" },
    { id: "oled", label: "OLED" },
] as const;

export type DarkThemeId = (typeof DARK_THEMES)[number]["id"];

const STORAGE_KEY = "dokk.darkTheme";
const DEFAULT_THEME: DarkThemeId = "zinc";

function isThemeId(value: string | null): value is DarkThemeId {
    return DARK_THEMES.some((theme) => theme.id === value);
}

class ThemeStore {
    id = $state<DarkThemeId>(DEFAULT_THEME);

    apply(id: DarkThemeId) {
        this.id = id;
        if (typeof document === "undefined") return;
        document.documentElement.dataset.theme = id;
        try {
            localStorage.setItem(STORAGE_KEY, id);
        } catch {
            /* private mode */
        }
    }

    hydrate() {
        if (typeof document === "undefined") return;
        let next: DarkThemeId = DEFAULT_THEME;
        try {
            const stored = localStorage.getItem(STORAGE_KEY);
            if (isThemeId(stored)) next = stored;
        } catch {
            /* private mode */
        }
        this.apply(next);
    }
}

export const theme = new ThemeStore();
