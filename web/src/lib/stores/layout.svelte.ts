import {
    clampWidth,
    computeColumns,
    drawerSidebarWidth,
    FALLBACK_METRICS,
    readLayoutMetrics,
    type Columns,
    type LayoutMetrics,
} from "$lib/layout/columns";

const STORAGE_KEY = "dokk.layout.widths";

type SavedWidths = {
    sidebar: number;
    rightbar: number | null;
};

function savedWidth(
    saved: unknown,
    key: "sidebar" | "rightbar",
): number | undefined {
    if (typeof saved !== "object" || saved === null) return undefined;
    const width: unknown = Reflect.get(saved, key);
    return typeof width === "number" && Number.isFinite(width)
        ? width
        : undefined;
}

class LayoutStore {
    metrics = $state<LayoutMetrics>({ ...FALLBACK_METRICS });
    viewportWidth = $state(1280);
    sidebarWidth = $state(FALLBACK_METRICS.sidebarDefault);
    sidebarClosed = $state(false);
    narrowExpanded = $state(false);
    rightbarWidth = $state<number | null>(null);
    dragging = $state(false);
    animating = $state(false);

    drawer = $derived(this.viewportWidth < this.metrics.drawerBreakpoint);
    narrow = $derived(this.viewportWidth < this.metrics.autoCollapse);
    sidebarCollapsed = $derived(
        this.narrow ? !this.narrowExpanded : this.sidebarClosed,
    );
    drawerOpen = $derived(this.drawer && !this.sidebarCollapsed);

    hydrate() {
        if (typeof document === "undefined") return;
        this.metrics = readLayoutMetrics();
        this.sidebarWidth = this.metrics.sidebarDefault;
        try {
            const raw = localStorage.getItem(STORAGE_KEY);
            if (raw === null) return;
            const saved: unknown = JSON.parse(raw);
            const sidebar = savedWidth(saved, "sidebar");
            const rightbar = savedWidth(saved, "rightbar");
            if (sidebar !== undefined && sidebar > 0) {
                this.sidebarWidth = clampWidth(
                    sidebar,
                    this.metrics.sidebarMin,
                    this.metrics.sidebarMax,
                );
            }
            if (rightbar !== undefined) {
                this.rightbarWidth = Math.max(
                    this.metrics.rightbarMin,
                    Math.round(rightbar),
                );
            }
        } catch {
            /* private mode or invalid JSON */
        }
    }

    persist() {
        if (typeof localStorage === "undefined") return;
        const payload: SavedWidths = {
            sidebar: this.sidebarWidth,
            rightbar: this.rightbarWidth,
        };
        try {
            localStorage.setItem(STORAGE_KEY, JSON.stringify(payload));
        } catch {
            /* private mode */
        }
    }

    setViewportWidth(width: number) {
        if (this.viewportWidth === width) return;
        const crossed =
            this.viewportWidth < this.metrics.autoCollapse !==
                width < this.metrics.autoCollapse ||
            this.viewportWidth < this.metrics.drawerBreakpoint !==
                width < this.metrics.drawerBreakpoint;
        if (crossed) this.narrowExpanded = false;
        this.viewportWidth = width;
        this.animating = false;
    }

    setSidebarWidth(px: number) {
        this.sidebarWidth = clampWidth(
            px,
            this.metrics.sidebarMin,
            this.metrics.sidebarMax,
        );
        this.persist();
    }

    setRightbarWidth(px: number) {
        this.rightbarWidth = clampWidth(
            px,
            this.metrics.rightbarMin,
            Math.max(
                this.metrics.rightbarMin,
                this.viewportWidth * this.metrics.rightbarMaxRatio,
            ),
        );
        this.persist();
    }

    ensureRightbarWidth() {
        if (this.rightbarWidth !== null) return;
        this.rightbarWidth = Math.max(
            this.metrics.rightbarMin,
            Math.round(this.viewportWidth * this.metrics.rightbarDefaultRatio),
        );
    }

    toggleSidebar() {
        this.animating = true;
        if (this.narrow) this.narrowExpanded = !this.narrowExpanded;
        else this.sidebarClosed = !this.sidebarClosed;
    }

    setSidebarExpanded(expanded: boolean) {
        this.animating = true;
        if (this.narrow) this.narrowExpanded = expanded;
        else this.sidebarClosed = !expanded;
    }

    closeDrawer() {
        if (!this.drawer) return;
        this.animating = true;
        this.narrowExpanded = false;
    }

    sidebarPreference(): number {
        if (this.sidebarCollapsed) return 0;
        return this.sidebarWidth > 0
            ? this.sidebarWidth
            : this.metrics.sidebarDefault;
    }

    rightbarPreference(open: boolean): number {
        if (!open) return 0;
        return (
            this.rightbarWidth ??
            Math.max(
                this.metrics.rightbarMin,
                Math.round(
                    this.viewportWidth * this.metrics.rightbarDefaultRatio,
                ),
            )
        );
    }

    columns(rightOpen: boolean): Columns {
        const collapsedWidth = this.drawer ? 0 : this.metrics.sidebarCollapsed;
        return computeColumns(
            this.viewportWidth,
            this.drawer ? 0 : this.sidebarPreference(),
            this.drawer ? 0 : this.rightbarPreference(rightOpen),
            collapsedWidth,
            this.metrics,
        );
    }

    drawerWidth(): number {
        return drawerSidebarWidth(
            this.sidebarWidth,
            this.viewportWidth,
            this.metrics,
        );
    }

    rightbarMax(open: boolean): number {
        const cols = this.columns(open);
        if (cols.rightbar === 0) return 0;
        return clampWidth(
            this.rightbarPreference(true),
            this.metrics.rightbarMin,
            this.viewportWidth * this.metrics.rightbarMaxRatio,
        );
    }
}

export const layout = new LayoutStore();
