#!/usr/bin/env python3
"""WCAG contrast-ratio gate for Dokk design tokens.

Pins the sRGB relative-luminance formula (threshold 0.04045, NOT legacy
0.03928) and rounds ratios to 2 decimal places. Enumerates semantic
surface/on-* pairs automatically from the contrastPairs array in
design/tokens.json and checks them against WCAG AA 4.5:1 (text) and
SC 1.4.11 3:1 (non-text: outline, focus-ring).

Golden self-test fixtures execute at import time: black/white == 21.0,
#767676/white == 4.54 (pass), #777777/white == 4.48 (fail).

If a pair fails, the script reports the failing token and exits non-zero.
When --fix is passed (integrator / D1 lane), it minimally adjusts the
offending semantic color value (preserving hue family) to reach exactly the
required threshold and writes back design/tokens.json. NEVER auto-fix without
explicit --fix.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
TOKENS_PATH = REPO_ROOT / "design" / "tokens.json"

# sRGB gamma threshold (WCAG 2.x spec, NOT the legacy 0.03928 approximation).
GAMMA_THRESHOLD = 0.04045


def hex_to_rgb(hex_str: str) -> tuple[float, float, float]:
    """Parse #RRGGBB into sRGB channel values in [0, 1]."""
    h = hex_str.lstrip("#")
    return (
        int(h[0:2], 16) / 255.0,
        int(h[2:4], 16) / 255.0,
        int(h[4:6], 16) / 255.0,
    )


def linearize(channel: float) -> float:
    """Convert a single sRGB channel to linear space."""
    if channel <= GAMMA_THRESHOLD:
        return channel / 12.92
    return ((channel + 0.055) / 1.055) ** 2.4


def relative_luminance(hex_str: str) -> float:
    """WCAG relative luminance of an #RRGGBB color."""
    r, g, b = hex_to_rgb(hex_str)
    return 0.2126 * linearize(r) + 0.7152 * linearize(g) + 0.0722 * linearize(b)


def contrast_ratio(fg: str, bg: str) -> float:
    """WCAG contrast ratio between two #RRGGBB colors."""
    l1 = relative_luminance(fg)
    l2 = relative_luminance(bg)
    lighter = max(l1, l2)
    darker = min(l1, l2)
    raw = (lighter + 0.05) / (darker + 0.05)
    return round(raw, 2)


# -- golden self-test fixtures --------------------------------------------------


def _self_test() -> None:
    assert contrast_ratio("#000000", "#ffffff") == 21.0, \
        f"black/white expected 21.0, got {contrast_ratio('#000000', '#ffffff')}"
    assert contrast_ratio("#767676", "#ffffff") == 4.54, \
        f"#767676/white expected 4.54, got {contrast_ratio('#767676', '#ffffff')}"
    assert contrast_ratio("#777777", "#ffffff") == 4.48, \
        f"#777777/white expected 4.48, got {contrast_ratio('#777777', '#ffffff')}"


_self_test()


# -- pair enumeration from contrastPairs ----------------------------------------


def enumerate_pairs(semantic: dict, component: dict | None = None) -> list[tuple[str, str, str, float]]:
    """Return (label, fg, bg, threshold) from contrastPairs arrays.

    Reads color.semantic.contrastPairs and (if present) color.component.contrastPairs.
    For each pair, checks both light and dark modes. Surface/on references are resolved
    against their owning section first, then fall back to the semantic section (for
    cross-references like border on background).
    Default threshold is 4.5 (WCAG AA text).
    """
    pairs: list[tuple[str, str, str, float]] = []

    def add_pairs(colors_section: dict, contrast_pairs: list, label_prefix: str, semantic_colors: dict | None = None) -> None:
        if not isinstance(contrast_pairs, list):
            return
        for mode in ("light", "dark"):
            colors = colors_section[mode]
            for entry in contrast_pairs:
                surface_role = entry["surface"]
                on_role = entry["on"]
                threshold = float(entry.get("threshold", 4.5))
                on_color = colors.get(on_role)
                if on_color is None and semantic_colors is not None:
                    on_color = semantic_colors[mode].get(on_role)
                surface_color = colors.get(surface_role)
                if surface_color is None and semantic_colors is not None:
                    surface_color = semantic_colors[mode].get(surface_role)
                if on_color is None or surface_color is None:
                    continue
                if on_color == "transparent" or surface_color == "transparent":
                    continue
                label = f"{label_prefix}{on_role}/{surface_role} ({mode})"
                pairs.append((label, on_color, surface_color, threshold))

    add_pairs(semantic, semantic.get("contrastPairs", []), "")

    if isinstance(component, dict) and "light" in component and "dark" in component:
        add_pairs(component, component.get("contrastPairs", []), "comp:", semantic)

    return pairs


# -- minimal adjuster (preserves hue family) ------------------------------------


def adjust_luminance(hex_str: str, target_lum: float, darken: bool) -> str:
    """Nudge a hex color toward target_lum by scaling its linear RGB channels,
    keeping hue constant. Does NOT change the hue -- only lightness."""
    r, g, b = hex_to_rgb(hex_str)
    r_lin = linearize(r)
    g_lin = linearize(g)
    b_lin = linearize(b)
    current = 0.2126 * r_lin + 0.7152 * g_lin + 0.0722 * b_lin

    if current <= 0:
        return hex_str

    scale = target_lum / current
    # clamp to avoid out-of-gamut extremes; walk in small steps
    scale = max(0.01, min(100.0, scale))

    r2 = min(1.0, max(0.0, r_lin * scale))
    g2 = min(1.0, max(0.0, g_lin * scale))
    b2 = min(1.0, max(0.0, b_lin * scale))

    def delinearize(c: float) -> int:
        if c <= GAMMA_THRESHOLD / 12.92:
            return round(c * 12.92 * 255)
        val = 1.055 * (c ** (1 / 2.4)) - 0.055
        return max(0, min(255, round(val * 255)))

    return f"#{delinearize(r2):02x}{delinearize(g2):02x}{delinearize(b2):02x}"


def clamp_adjust(hex_str: str, background: str, threshold: float) -> str | None:
    """Return a darker (or lighter, for dark backgrounds) hex value if the
    current pair fails the threshold; None if it already passes."""
    current = contrast_ratio(hex_str, background)
    if current >= threshold:
        return None

    bg_lum = relative_luminance(background)
    fg_lum = relative_luminance(hex_str)

    if abs(bg_lum) < 1e-9:
        return None

    # Binary search the target foreground luminance so that
    # (target_lum + 0.05) / (bg_lum + 0.05) == threshold  (when fg > bg)
    # or the inverse when bg > fg
    if fg_lum >= bg_lum:
        target_lum = threshold * (bg_lum + 0.05) - 0.05
    else:
        target_lum = (bg_lum + 0.05) / threshold - 0.05

    target_lum = max(0.0, min(1.0, target_lum))

    adjusted = hex_str
    for _ in range(30):
        adjusted = adjust_luminance(adjusted, target_lum, fg_lum < bg_lum)
        new_ratio = contrast_ratio(adjusted, background)
        if new_ratio >= threshold:
            break
    return adjusted


# -- main -----------------------------------------------------------------------


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--fix", action="store_true",
        help="minimally adjust failing token values (preserving hue) and write back tokens.json"
    )
    args = parser.parse_args()

    tokens = json.loads(TOKENS_PATH.read_text(encoding="utf-8"))
    semantic = tokens["color"]["semantic"]
    component = tokens["color"].get("component")
    pairs = enumerate_pairs(semantic, component)

    themes = tokens["color"].get("themes")
    if isinstance(themes, dict):
        for theme_id, theme in themes.items():
            theme_semantic = {
                "light": semantic["light"],
                "dark": theme["semantic"],
                "contrastPairs": semantic.get("contrastPairs", []),
            }
            theme_component = None
            if isinstance(component, dict) and isinstance(theme.get("component"), dict):
                theme_component = {
                    "light": component["light"],
                    "dark": theme["component"],
                    "contrastPairs": component.get("contrastPairs", []),
                }
            for label, fg, bg, threshold in enumerate_pairs(theme_semantic, theme_component):
                if "(dark)" in label:
                    pairs.append((f"theme:{theme_id}:{label}", fg, bg, threshold))

    failures: list[str] = []
    for label, fg, bg, threshold in pairs:
        ratio = contrast_ratio(fg, bg)
        status = "PASS" if ratio >= threshold else "FAIL"
        print(f"check-contrast: {label}  {fg} / {bg}  {ratio:.2f}:1  ({status})")
        if ratio < threshold:
            failures.append((label, fg, bg, threshold, ratio))

    if not failures:
        print(f"check-contrast: OK -- {len(pairs)} pairs, all pass")
        return

    print(f"\ncheck-contrast: {len(failures)} pair(s) below threshold:", file=sys.stderr)
    for label, fg, bg, threshold, ratio in failures:
        print(f"  {label}: {ratio:.2f}:1 < {threshold}:1 ({fg} / {bg})", file=sys.stderr)

    if args.fix:
        adjustments: list[str] = []
        updated = json.loads(TOKENS_PATH.read_text(encoding="utf-8"))
        for label, fg, bg, threshold, ratio in failures:
            adjusted = clamp_adjust(fg, bg, threshold)
            if adjusted is None or adjusted == fg:
                print(f"check-contrast: could not adjust {label} automatically", file=sys.stderr)
                continue
            # Find which role and mode this fg belongs to
            for mode in ("light", "dark"):
                # Check both semantic and component color sections
                for color_section in ("semantic", "component"):
                    section = updated["color"].get(color_section)
                    if not isinstance(section, dict):
                        continue
                    for role, val in section[mode].items():
                        if val == fg and f"{role}/" in label and f"({mode})" in label:
                            parts = label.split("/")
                            fg_role = parts[0].removeprefix("comp:")
                            if role == fg_role:
                                section[mode][role] = adjusted
                                adjustments.append(
                                    f"  {color_section}.{role} ({mode}): {fg} -> {adjusted} "
                                    f"(ratio {ratio:.2f} -> {contrast_ratio(adjusted, bg):.2f})"
                                )
                                break
        if adjustments:
            TOKENS_PATH.write_text(
                json.dumps(updated, indent=2, ensure_ascii=False) + "\n",
                encoding="utf-8",
            )
            print(f"check-contrast: adjusted {len(adjustments)} token(s):", file=sys.stderr)
            for a in adjustments:
                print(a, file=sys.stderr)
        else:
            print("check-contrast: no automatic adjustments applied", file=sys.stderr)

    sys.exit(1)


if __name__ == "__main__":
    main()