const HAIRLINE_WIDTH = "--dokk-hairline-width";
const HAIRLINE_TOKEN = "--dokk-borderWidth-hairline";
const HAIRLINE_FALLBACK = 0.5;

function hairlineTokenPx(root: HTMLElement): number {
    const raw = getComputedStyle(root).getPropertyValue(HAIRLINE_TOKEN).trim();
    const parsed = Number.parseFloat(raw);
    return Number.isFinite(parsed) && parsed > 0 ? parsed : HAIRLINE_FALLBACK;
}

export function installHairlineWidth(): () => void {
    if (typeof document === "undefined") return () => {};
    const view = document.defaultView;
    if (view === null) return () => {};

    const root = document.documentElement;
    const previousWidth = root.style.getPropertyValue(HAIRLINE_WIDTH);
    const previousPriority = root.style.getPropertyPriority(HAIRLINE_WIDTH);
    const matchMedia =
        typeof view.matchMedia === "function"
            ? view.matchMedia.bind(view)
            : undefined;
    let resolution: MediaQueryList | undefined;

    const updateStroke = (): void => {
        const dpr = view.devicePixelRatio > 0 ? view.devicePixelRatio : 1;
        const hairline = hairlineTokenPx(root);
        const width = Math.max(1, Math.floor(hairline * dpr)) / dpr;
        root.style.setProperty(HAIRLINE_WIDTH, `${width}px`);
        resolution?.removeEventListener("change", updateStroke);
        resolution = matchMedia?.(`(resolution: ${dpr}dppx)`);
        resolution?.addEventListener("change", updateStroke);
    };

    updateStroke();
    return () => {
        resolution?.removeEventListener("change", updateStroke);
        if (previousWidth === "") root.style.removeProperty(HAIRLINE_WIDTH);
        else
            root.style.setProperty(
                HAIRLINE_WIDTH,
                previousWidth,
                previousPriority,
            );
    };
}
