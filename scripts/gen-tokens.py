#!/usr/bin/env python3
"""Dokk design-token generator.

Single source of truth: design/tokens.json. Emits two generated artifacts:

  * apple/Shared/Theme/DokkTheme.swift  — SwiftUI theme (colors, spacing, radius, fonts)
  * design/generated/tokens.css         — web/CSS mirror of the same tokens

Properties:
  * stdlib only (json, argparse, pathlib, sys, re)
  * deterministic and byte-stable: no timestamps, iteration follows the JSON
    insertion order of tokens.json, files end with exactly one trailing newline
  * modes: default writes both files; --check diffs generated output against
    what is on disk and exits 1 on drift (this is what `make tokens-check` runs)
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
TOKENS_PATH = REPO_ROOT / "design" / "tokens.json"
SWIFT_PATH = REPO_ROOT / "apple" / "Shared" / "Theme" / "DokkTheme.swift"
CSS_PATH = REPO_ROOT / "design" / "generated" / "tokens.css"

HEX_RE = re.compile(r"^#[0-9a-f]{6}$")
IDENT_RE = re.compile(r"^[a-z][A-Za-z0-9]*$")
SCALE_KEY_RE = re.compile(r"^[0-9]{1,4}$")


def fail(message: str) -> "NoReturn":  # type: ignore[valid-type]
    print(f"gen-tokens: error: {message}", file=sys.stderr)
    sys.exit(1)


def check_ident(kind: str, key: str, where: str) -> None:
    if not IDENT_RE.match(key):
        fail(f"{kind} key '{key}' in {where} is not a lowerCamelCase identifier")


def check_hex(kind: str, key: str, value: str, where: str) -> None:
    if not isinstance(value, str) or not HEX_RE.match(value):
        fail(f"{kind} '{key}' in {where} must be a lowercase hex string #RRGGBB, got {value!r}")


def check_number(kind: str, key: str, value: object, where: str) -> float:
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        fail(f"{kind} '{key}' in {where} must be a number, got {value!r}")
    return float(value)


def fmt_num(value: float) -> str:
    """Render a number without a trailing .0 for integral values."""
    if value == int(value):
        return str(int(value))
    return repr(value)


def hex_to_u32(value: str) -> str:
    return f"0x{value[1:].upper()}"


def validate_flat_number_map(section: object, label: str, required: bool = True) -> None:
    """Validate a top-level object whose values are all numbers."""
    if section is None:
        if required:
            fail(f"tokens.json must define a '{label}' object")
        return
    if not isinstance(section, dict):
        fail(f"tokens.json '{label}' must be an object")
    if required and not section:
        fail(f"tokens.json '{label}' must be non-empty")
    for key, value in section.items():
        check_ident(label, key, label)
        check_number(f"{label} token", key, value, label)


def validate_layout(layout: object) -> None:
    """Validate the layout section (optional nested objects)."""
    if layout is None:
        return
    if not isinstance(layout, dict):
        fail("tokens.json 'layout' must be an object")

    window = layout.get("window")
    if isinstance(window, dict):
        for field in ("minWidth", "idealWidth", "minHeight", "idealHeight"):
            if field not in window:
                fail(f"layout.window must define '{field}'")
            check_number("layout.window", field, window[field], "layout.window")

    sign_in = layout.get("signIn")
    if isinstance(sign_in, dict):
        for field in ("fieldMaxWidth", "buttonMaxWidth"):
            if field not in sign_in:
                fail(f"layout.signIn must define '{field}'")
            check_number("layout.signIn", field, sign_in[field], "layout.signIn")


def load_tokens() -> dict:
    if not TOKENS_PATH.is_file():
        fail(f"token source not found: {TOKENS_PATH}")
    try:
        tokens = json.loads(TOKENS_PATH.read_text(encoding="utf-8"))
    except json.JSONDecodeError as exc:
        fail(f"{TOKENS_PATH} is not valid JSON: {exc}")
    if not isinstance(tokens, dict):
        fail("tokens.json must be a JSON object")

    meta = tokens.get("meta")
    if not isinstance(meta, dict) or "name" not in meta or "version" not in meta:
        fail("tokens.json must define meta.name and meta.version")

    color = tokens.get("color")
    if not isinstance(color, dict):
        fail("tokens.json must define a 'color' object")
    primitive = color.get("primitive")
    semantic = color.get("semantic")
    if not isinstance(primitive, dict) or not primitive:
        fail("tokens.json must define color.primitive")
    if not isinstance(semantic, dict) or "light" not in semantic or "dark" not in semantic:
        fail("tokens.json must define color.semantic.light and color.semantic.dark")
    for mode in ("light", "dark"):
        if not isinstance(semantic[mode], dict) or not semantic[mode]:
            fail(f"color.semantic.{mode} must be a non-empty object")
    if list(semantic["light"].keys()) != list(semantic["dark"].keys()):
        fail("color.semantic.light and color.semantic.dark must define the same role names, in the same order")
    for mode in ("light", "dark"):
        for role, value in semantic[mode].items():
            check_ident("semantic role", role, f"color.semantic.{mode}")
            check_hex("semantic color", role, value, f"color.semantic.{mode}")
    for family, scale in primitive.items():
        check_ident("primitive family", family, "color.primitive")
        if not isinstance(scale, dict) or not scale:
            fail(f"color.primitive.{family} must be a non-empty object")
        for stop, value in scale.items():
            if not SCALE_KEY_RE.match(str(stop)):
                fail(f"primitive stop '{stop}' in color.primitive.{family} must be a numeric string")
            check_hex("primitive color", f"{family}-{stop}", value, f"color.primitive.{family}")

    for group in ("spacing", "radius"):
        validate_flat_number_map(tokens.get(group), group, required=True)

    # New optional categories (D1).
    validate_flat_number_map(tokens.get("borderWidth"), "borderWidth", required=False)
    validate_flat_number_map(tokens.get("iconSize"), "iconSize", required=False)
    validate_layout(tokens.get("layout"))

    font = tokens.get("font")
    if not isinstance(font, dict):
        fail("tokens.json must define a 'font' object")
    for key in ("family", "size", "weight", "style"):
        if not isinstance(font.get(key), dict) or not font[key]:
            fail(f"font.{key} must be a non-empty object")
    for name, value in font["size"].items():
        check_ident("font size", name, "font.size")
        check_number("font size", name, value, "font.size")
    for name, value in font["weight"].items():
        check_ident("font weight", name, "font.weight")
        check_number("font weight", name, value, "font.weight")
    for name, spec in font["style"].items():
        check_ident("font style", name, "font.style")
        if not isinstance(spec, dict):
            fail(f"font.style.{name} must be an object")
        for ref_key in ("size", "weight"):
            ref = spec.get(ref_key)
            if ref not in font[ref_key]:
                fail(f"font.style.{name}.{ref_key} references unknown {ref_key} {ref!r}")
        family = spec.get("family", "system")
        if family not in font["family"]:
            fail(f"font.style.{name}.family references unknown family {family!r}")
    return tokens


def render_swift(tokens: dict) -> str:
    meta = tokens["meta"]
    semantic = tokens["color"]["semantic"]
    light = semantic["light"]
    dark = semantic["dark"]
    font = tokens["font"]

    out: list[str] = []
    add = out.append

    add("// GENERATED by scripts/gen-tokens.py — DO NOT EDIT BY HAND.")
    add(f"// Source of truth: design/tokens.json ({meta['name']} v{meta['version']}).")
    add("// Regenerate with: make tokens")
    add("")
    add("import SwiftUI")
    add("")
    add("#if canImport(UIKit)")
    add("import UIKit")
    add("#elseif canImport(AppKit)")
    add("import AppKit")
    add("#endif")
    add("")
    add(f"/// {meta['name']} design tokens (v{meta['version']}): colors, spacing, radius, border-widths, icon sizes, layout metrics and typography.")
    add("///")
    add("/// Palette colors are asset-catalog-free dynamic Colors: each resolves its light or dark")
    add("/// value from the active trait collection (UIKit) or appearance (AppKit) at render time.")
    add("public enum DokkTheme {")
    add("")
    add("    // MARK: - Dynamic color plumbing")
    add("")
    add("    private static func components(_ hex: UInt32) -> (red: CGFloat, green: CGFloat, blue: CGFloat) {")
    add("        (")
    add("            CGFloat((hex >> 16) & 0xFF) / 255.0,")
    add("            CGFloat((hex >> 8) & 0xFF) / 255.0,")
    add("            CGFloat(hex & 0xFF) / 255.0,")
    add("        )")
    add("    }")
    add("")
    add("    /// sRGB color that switches between a light and a dark hex value with the")
    add("    /// environment, without requiring an asset catalog.")
    add("    static func dynamicColor(light: UInt32, dark: UInt32) -> Color {")
    add("        #if canImport(UIKit)")
    add("        return Color(uiColor: UIColor { traits in")
    add("            let hex = traits.userInterfaceStyle == .dark ? dark : light")
    add("            let c = DokkTheme.components(hex)")
    add("            return UIColor(red: c.red, green: c.green, blue: c.blue, alpha: 1)")
    add("        })")
    add("        #elseif canImport(AppKit)")
    add("        return Color(nsColor: NSColor(name: nil) { appearance in")
    add("            let isDark = appearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua")
    add("            let c = DokkTheme.components(isDark ? dark : light)")
    add("            return NSColor(srgbRed: c.red, green: c.green, blue: c.blue, alpha: 1)")
    add("        })")
    add("        #else")
    add("        let c = DokkTheme.components(light)")
    add("        return Color(.sRGB, red: c.red, green: c.green, blue: c.blue, opacity: 1)")
    add("        #endif")
    add("    }")
    add("")
    add("    // MARK: - Palette")
    add("")
    add("    /// Semantic colors. Every view must take color from here — no ad-hoc literals.")
    add("    public enum Palette {")
    for role in light:
        add(
            f"        public static let {role}: Color = "
            f"DokkTheme.dynamicColor(light: {hex_to_u32(light[role])}, dark: {hex_to_u32(dark[role])})"
        )
    add("    }")
    add("")
    add("    // MARK: - Metrics")
    add("")
    add("    /// Layout spacing in points.")
    add("    public enum Spacing {")
    for key, value in tokens["spacing"].items():
        add(f"        public static let {key}: CGFloat = {fmt_num(float(value))}")
    add("    }")
    add("")
    add("    /// Corner radii in points.")
    add("    public enum Radius {")
    for key, value in tokens["radius"].items():
        add(f"        public static let {key}: CGFloat = {fmt_num(float(value))}")
    add("    }")
    add("")

    # borderWidth (D1)
    border_width = tokens.get("borderWidth")
    if isinstance(border_width, dict) and border_width:
        add("    /// Stroke widths in points.")
        add("    public enum BorderWidth {")
        for key, value in border_width.items():
            add(f"        public static let {key}: CGFloat = {fmt_num(float(value))}")
        add("    }")
        add("")

    # iconSize (D1)
    icon_size = tokens.get("iconSize")
    if isinstance(icon_size, dict) and icon_size:
        add("    /// Standard icon sizes in points.")
        add("    public enum IconSize {")
        for key, value in icon_size.items():
            add(f"        public static let {key}: CGFloat = {fmt_num(float(value))}")
        add("    }")
        add("")

    # layout (D1)
    layout = tokens.get("layout")
    if isinstance(layout, dict):
        add("    /// Window and view-layout metrics.")
        add("    public enum Layout {")
        window = layout.get("window")
        if isinstance(window, dict):
            add("        public enum Window {")
            for key in ("minWidth", "idealWidth", "minHeight", "idealHeight"):
                add(f"            public static let {key}: CGFloat = {fmt_num(float(window[key]))}")
            add("        }")
        sign_in = layout.get("signIn")
        if isinstance(sign_in, dict):
            add("        public enum SignIn {")
            for key in ("fieldMaxWidth", "buttonMaxWidth"):
                add(f"            public static let {key}: CGFloat = {fmt_num(float(sign_in[key]))}")
            add("        }")
        add("    }")
        add("")

    add("    // MARK: - Typography")
    add("")
    add("    /// Composed font styles from the token type ramp.")
    add("    public enum Fonts {")
    for name, spec in font["style"].items():
        size = fmt_num(float(font["size"][spec["size"]]))
        weight = spec["weight"]
        if spec.get("family", "system") == "mono":
            add(
                f"        public static let {name}: Font = "
                f".system(size: {size}, weight: .{weight}, design: .monospaced)"
            )
        else:
            add(
                f"        public static let {name}: Font = "
                f".system(size: {size}, weight: .{weight})"
            )
    add("    }")
    add("}")
    add("")
    add("public extension Font {")
    for name in font["style"]:
        add(f"    static var dokk{name[0].upper()}{name[1:]}: Font {{ DokkTheme.Fonts.{name} }}")
    add("}")
    add("")
    return "\n".join(out)


def render_css(tokens: dict) -> str:
    meta = tokens["meta"]
    semantic = tokens["color"]["semantic"]
    font = tokens["font"]

    out: list[str] = []
    add = out.append

    add("/* GENERATED by scripts/gen-tokens.py — DO NOT EDIT BY HAND. */")
    add(f"/* Source of truth: design/tokens.json ({meta['name']} v{meta['version']}). */")
    add(f"/* {meta['name']} design tokens — Regenerate with: make tokens */")
    add("")
    add(":root {")
    add("  /* Color primitives */")
    for family, scale in tokens["color"]["primitive"].items():
        for stop, value in scale.items():
            add(f"  --dokk-color-{family}-{stop}: {value};")
    add("")
    add("  /* Semantic colors (light default) */")
    for role, value in semantic["light"].items():
        add(f"  --dokk-semantic-{role}: {value};")
    add("")
    add("  /* Spacing (CSS px == design pt at 1x) */")
    for key, value in tokens["spacing"].items():
        add(f"  --dokk-spacing-{key}: {fmt_num(float(value))}px;")
    add("")
    add("  /* Radius */")
    for key, value in tokens["radius"].items():
        add(f"  --dokk-radius-{key}: {fmt_num(float(value))}px;")
    add("")

    # borderWidth (D1)
    border_width = tokens.get("borderWidth")
    if isinstance(border_width, dict) and border_width:
        add("  /* Border widths */")
        for key, value in border_width.items():
            add(f"  --dokk-borderWidth-{key}: {fmt_num(float(value))}px;")
        add("")

    # iconSize (D1)
    icon_size = tokens.get("iconSize")
    if isinstance(icon_size, dict) and icon_size:
        add("  /* Icon sizes */")
        for key, value in icon_size.items():
            add(f"  --dokk-iconSize-{key}: {fmt_num(float(value))}px;")
        add("")

    # layout (D1)
    layout = tokens.get("layout")
    if isinstance(layout, dict):
        window = layout.get("window")
        if isinstance(window, dict):
            add("  /* Window layout metrics */")
            for key in ("minWidth", "idealWidth", "minHeight", "idealHeight"):
                add(f"  --dokk-layout-window-{key}: {fmt_num(float(window[key]))}px;")
            add("")
        sign_in = layout.get("signIn")
        if isinstance(sign_in, dict):
            add("  /* Sign-in layout metrics */")
            for key in ("fieldMaxWidth", "buttonMaxWidth"):
                add(f"  --dokk-layout-signIn-{key}: {fmt_num(float(sign_in[key]))}px;")
            add("")

    add("  /* Font families */")
    for name, value in font["family"].items():
        add(f"  --dokk-font-family-{name}: {value};")
    add("")
    add("  /* Font sizes */")
    for name, value in font["size"].items():
        add(f"  --dokk-font-size-{name}: {fmt_num(float(value))}px;")
    add("")
    add("  /* Font weights */")
    for name, value in font["weight"].items():
        add(f"  --dokk-font-weight-{name}: {fmt_num(float(value))};")
    add("")
    add("  /* Composed styles — use as: font: var(--dokk-style-body); */")
    for name, spec in font["style"].items():
        weight = fmt_num(float(font["weight"][spec["weight"]]))
        size = fmt_num(float(font["size"][spec["size"]]))
        family = spec.get("family", "system")
        add(f"  --dokk-style-{name}: {weight} {size}px var(--dokk-font-family-{family});")
    add("}")
    add("")
    add("@media (prefers-color-scheme: dark) {")
    add("  :root {")
    add("    /* Semantic colors (dark) */")
    for role, value in semantic["dark"].items():
        add(f"    --dokk-semantic-{role}: {value};")
    add("  }")
    add("}")
    add("")
    return "\n".join(out)


def generate() -> dict[Path, str]:
    tokens = load_tokens()
    return {SWIFT_PATH: render_swift(tokens), CSS_PATH: render_css(tokens)}


def main() -> None:
    parser = argparse.ArgumentParser(description="Generate Dokk design-token outputs from design/tokens.json")
    parser.add_argument("--check", action="store_true",
                        help="do not write; exit 1 if outputs on disk differ from generated content")
    args = parser.parse_args()

    outputs = generate()

    if args.check:
        drifted: list[str] = []
        for path, content in outputs.items():
            on_disk = path.read_text(encoding="utf-8") if path.is_file() else None
            if on_disk != content:
                drifted.append(path.relative_to(REPO_ROOT).as_posix())
        if drifted:
            print("gen-tokens: generated outputs are stale:", file=sys.stderr)
            for d in drifted:
                print(f"  - {d}", file=sys.stderr)
            print("gen-tokens: run `make tokens` and commit the result", file=sys.stderr)
            sys.exit(1)
        print("gen-tokens: outputs are up to date")
        return

    for path, content in outputs.items():
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8")
        print(f"gen-tokens: wrote {path.relative_to(REPO_ROOT).as_posix()}")


if __name__ == "__main__":
    main()