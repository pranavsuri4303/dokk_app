export type Columns = { sidebar: number; center: number; rightbar: number };

export type LayoutMetrics = {
    centerMin: number;
    sidebarMin: number;
    sidebarMax: number;
    sidebarDefault: number;
    sidebarCollapsed: number;
    drawerBreakpoint: number;
    autoCollapse: number;
    rightbarMin: number;
    rightbarMaxRatio: number;
    rightbarDefaultRatio: number;
    drawerReserve: number;
};

export const FALLBACK_METRICS: LayoutMetrics = {
    centerMin: 400,
    sidebarMin: 264,
    sidebarMax: 420,
    sidebarDefault: 280,
    sidebarCollapsed: 56,
    drawerBreakpoint: 768,
    autoCollapse: 1024,
    rightbarMin: 300,
    rightbarMaxRatio: 0.7,
    rightbarDefaultRatio: 0.45,
    drawerReserve: 48,
};

function readTokenNumber(name: string, fallback: number): number {
    if (typeof document === "undefined") return fallback;
    const raw = getComputedStyle(document.documentElement)
        .getPropertyValue(name)
        .trim();
    const parsed = Number.parseFloat(raw);
    return Number.isFinite(parsed) ? parsed : fallback;
}

export function readLayoutMetrics(): LayoutMetrics {
    return {
        centerMin: readTokenNumber(
            "--dokk-layout-frame-centerMin",
            FALLBACK_METRICS.centerMin,
        ),
        sidebarMin: readTokenNumber(
            "--dokk-layout-sidebar-minWidth",
            FALLBACK_METRICS.sidebarMin,
        ),
        sidebarMax: readTokenNumber(
            "--dokk-layout-sidebar-maxWidth",
            FALLBACK_METRICS.sidebarMax,
        ),
        sidebarDefault: readTokenNumber(
            "--dokk-layout-sidebar-defaultWidth",
            FALLBACK_METRICS.sidebarDefault,
        ),
        sidebarCollapsed: readTokenNumber(
            "--dokk-layout-sidebar-collapsedWidth",
            FALLBACK_METRICS.sidebarCollapsed,
        ),
        drawerBreakpoint: readTokenNumber(
            "--dokk-layout-breakpoint-md",
            FALLBACK_METRICS.drawerBreakpoint,
        ),
        autoCollapse: readTokenNumber(
            "--dokk-layout-breakpoint-lg",
            FALLBACK_METRICS.autoCollapse,
        ),
        rightbarMin: readTokenNumber(
            "--dokk-layout-rightbar-minWidth",
            FALLBACK_METRICS.rightbarMin,
        ),
        rightbarMaxRatio: readTokenNumber(
            "--dokk-layout-rightbar-maxRatio",
            FALLBACK_METRICS.rightbarMaxRatio,
        ),
        rightbarDefaultRatio: readTokenNumber(
            "--dokk-layout-rightbar-defaultRatio",
            FALLBACK_METRICS.rightbarDefaultRatio,
        ),
        drawerReserve: readTokenNumber(
            "--dokk-layout-frame-drawerReserve",
            FALLBACK_METRICS.drawerReserve,
        ),
    };
}

export function clampWidth(px: number, min: number, max: number): number {
    return Math.min(max, Math.max(min, Math.round(px)));
}

export function computeColumns(
    viewport: number,
    sidebar: number,
    rightbar: number,
    collapsedWidth: number,
    metrics: LayoutMetrics,
    centeredSidebar = false,
): Columns {
    const s =
        sidebar === 0
            ? collapsedWidth
            : centeredSidebar
              ? viewport / 2
              : clampWidth(sidebar, metrics.sidebarMin, metrics.sidebarMax);
    const available = viewport - s - metrics.centerMin;
    const r =
        rightbar === 0 || available < metrics.rightbarMin
            ? 0
            : Math.min(
                  available,
                  clampWidth(
                      rightbar,
                      metrics.rightbarMin,
                      viewport * metrics.rightbarMaxRatio,
                  ),
              );
    return { sidebar: s, center: Math.max(0, viewport - s - r), rightbar: r };
}

export function drawerSidebarWidth(
    preference: number,
    viewport: number,
    metrics: LayoutMetrics,
): number {
    const width = preference > 0 ? preference : metrics.sidebarDefault;
    return Math.min(width, Math.max(0, viewport - metrics.drawerReserve));
}
