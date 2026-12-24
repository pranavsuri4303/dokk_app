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
  * validates tokens.json against design/tokens.schema.json at load time
    (minimal stdlib schema validator — type, required, enum, pattern coverage)
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
TOKENS_PATH = REPO_ROOT / "design" / "tokens.json"
SCHEMA_PATH = REPO_ROOT / "design" / "tokens.schema.json"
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


# ── minimal JSON Schema validator (stdlib-only) ──────────────────────────


def validate_schema_instance(schema: object, instance: object, path: str = "$") -> list[str]:
    """Validate *instance* against a JSON Schema *schema* (draft 2020-12 subset).

    Coverage: type (string, number, integer, object, array, boolean),
    required (array of strings), properties (object), additionalProperties
    (boolean only — not object-schema), minProperties / minItems / maxItems
    (integer), pattern (string regex), propertyNames (object with pattern
    only), enum (array).

    Gaps (by design — not needed for this schema): allOf/anyOf/oneOf,
    $ref/$defs, additionalProperties as object-schema, if/then/else,
    dependentRequired, dependentSchemas, format, const, items (tuple),
    contains, minLength/maxLength, patternProperties, unevaluatedProperties.
    """

    errors: list[str] = []

    def _err(msg: str) -> None:
        errors.append(f"{path}: {msg}")

    if not isinstance(schema, dict):
        _err("schema is not a JSON object")
        return errors

    s_type = schema.get("type")
    if s_type is not None:
        type_ok = False
        if s_type == "string":
            type_ok = isinstance(instance, str)
        elif s_type == "number":
            type_ok = isinstance(instance, (int, float)) and not isinstance(instance, bool)
        elif s_type == "integer":
            type_ok = isinstance(instance, int) and not isinstance(instance, bool)
        elif s_type == "object":
            type_ok = isinstance(instance, dict)
        elif s_type == "array":
            type_ok = isinstance(instance, list)
        elif s_type == "boolean":
            type_ok = isinstance(instance, bool)
        elif isinstance(s_type, list):
            type_ok = any(_check_single_type(t, instance) for t in s_type)
        if not type_ok:
            expected = s_type if isinstance(s_type, str) else " | ".join(s_type)
            _err(f"expected type {expected}, got {_type_name(instance)}")
            return errors  # stop on type mismatch

    if isinstance(instance, dict):
        # required
        for req_key in schema.get("required", []):
            if req_key not in instance:
                _err(f"missing required property '{req_key}'")

        # minProperties
        mins = schema.get("minProperties")
        if isinstance(mins, int) and len(instance) < mins:
            _err(f"expected at least {mins} properties, got {len(instance)}")

        # propertyNames
        pn = schema.get("propertyNames")
        if isinstance(pn, dict) and "pattern" in pn:
            pn_re = re.compile(pn["pattern"])
            for k in instance:
                if not pn_re.match(str(k)):
                    _err(f"property name '{k}' does not match pattern '{pn['pattern']}'")

        # properties
        props = schema.get("properties")
        if isinstance(props, dict):
            for prop_key, prop_schema in props.items():
                if prop_key in instance:
                    sub_errors = validate_schema_instance(prop_schema, instance[prop_key], f"{path}.{prop_key}")
                    errors.extend(sub_errors)

        # additionalProperties
        ap = schema.get("additionalProperties")
        if ap is False:
            allowed = set(props.keys()) if isinstance(props, dict) else set()
            for k in instance:
                if k not in allowed:
                    _err(f"additional property '{k}' not allowed")

        # pattern (for string values in object context — edge case, not typically used)
        pat = schema.get("pattern")
        if isinstance(pat, str) and isinstance(instance, str):
            if not re.compile(pat).match(instance):
                _err(f"value '{instance}' does not match pattern '{pat}'")

        # enum
        enum_vals = schema.get("enum")
        if isinstance(enum_vals, list):
            if instance not in enum_vals:
                _err(f"value {instance!r} not in enum {enum_vals}")

        # nested additionalProperties as schema (when values are discrete types)
        if isinstance(ap, dict) and ap.get("type"):
            allowed_props = set(props.keys()) if isinstance(props, dict) else set()
            for k, v in instance.items():
                if k not in allowed_props:
                    sub_errors = validate_schema_instance(ap, v, f"{path}.{k}")
                    errors.extend(sub_errors)

    elif isinstance(instance, list):
        mins = schema.get("minItems")
        if isinstance(mins, int) and len(instance) < mins:
            _err(f"expected at least {mins} items, got {len(instance)}")
        maxs = schema.get("maxItems")
        if isinstance(maxs, int) and len(instance) > maxs:
            _err(f"expected at most {maxs} items, got {len(instance)}")
        items_schema = schema.get("items")
        if isinstance(items_schema, dict):
            for i, item in enumerate(instance):
                sub_errors = validate_schema_instance(items_schema, item, f"{path}[{i}]")
                errors.extend(sub_errors)

    elif isinstance(instance, str):
        pat = schema.get("pattern")
        if isinstance(pat, str):
            if not re.compile(pat).match(instance):
                _err(f"'{instance}' does not match pattern '{pat}'")
        enum_vals = schema.get("enum")
        if isinstance(enum_vals, list):
            if instance not in enum_vals:
                _err(f"value {instance!r} not in enum {enum_vals}")

    return errors


def _check_single_type(t: str, instance: object) -> bool:
    if t == "string":
        return isinstance(instance, str)
    if t == "number":
        return isinstance(instance, (int, float)) and not isinstance(instance, bool)
    if t == "integer":
        return isinstance(instance, int) and not isinstance(instance, bool)
    if t == "object":
        return isinstance(instance, dict)
    if t == "array":
        return isinstance(instance, list)
    if t == "boolean":
        return isinstance(instance, bool)
    return False


def _type_name(instance: object) -> str:
    if isinstance(instance, bool):
        return "boolean"
    if isinstance(instance, int):
        return "integer"
    if isinstance(instance, float):
        return "number"
    if isinstance(instance, str):
        return "string"
    if isinstance(instance, list):
        return "array"
    if isinstance(instance, dict):
        return "object"
    return type(instance).__name__


# ── old-name → new-name alias map for backward-compatible Swift API ──────
# These aliases let existing Swift consumers (e.g. DokkTheme.Palette.text)
# compile unchanged while the canonical names follow M3 on-* pairing.

OLD_NAME_ALIASES: dict[str, str] = {
    "text": "onBackground",
    "textSecondary": "onSurfaceSecondary",
    "textMuted": "onSurfaceMuted",
    "accentText": "onAccent",
    "border": "outline",
    "codeBackground": "codeSurface",
    "toolEventBackground": "toolEventSurface",
    "citationBackground": "citationSurface",
}


# ── appleTextStyle → SwiftUI Font.TextStyle mapping ──────────────────────

APPLE_TEXT_STYLE_SWIFT: dict[str, str] = {
    "caption": ".caption",
    "body": ".body",
    "headline": ".headline",
    "title2": ".title2",
    "title": ".title",
}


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

    sidebar = layout.get("sidebar")
    if isinstance(sidebar, dict):
        for field in ("minWidth", "maxWidth", "defaultWidth"):
            if field not in sidebar:
                fail(f"layout.sidebar must define '{field}'")
            check_number("layout.sidebar", field, sidebar[field], "layout.sidebar")

    content = layout.get("content")
    if isinstance(content, dict):
        if "maxWidth" not in content:
            fail("layout.content must define 'maxWidth'")
        check_number("layout.content", "maxWidth", content["maxWidth"], "layout.content")

    breakpoints = layout.get("breakpoints")
    if isinstance(breakpoints, dict):
        for key, value in breakpoints.items():
            check_ident("layout.breakpoints", key, "layout.breakpoints")
            check_number("layout.breakpoints", key, value, "layout.breakpoints")


def load_tokens() -> dict:
    if not TOKENS_PATH.is_file():
        fail(f"token source not found: {TOKENS_PATH}")
    try:
        tokens = json.loads(TOKENS_PATH.read_text(encoding="utf-8"))
    except json.JSONDecodeError as exc:
        fail(f"{TOKENS_PATH} is not valid JSON: {exc}")
    if not isinstance(tokens, dict):
        fail("tokens.json must be a JSON object")

    # Schema validation (minimal JSON Schema validator — stdlib only)
    if SCHEMA_PATH.is_file():
        try:
            schema = json.loads(SCHEMA_PATH.read_text(encoding="utf-8"))
        except json.JSONDecodeError as exc:
            fail(f"{SCHEMA_PATH} is not valid JSON: {exc}")
        schema_errors = validate_schema_instance(schema, tokens)
        if schema_errors:
            for err in schema_errors:
                print(f"gen-tokens: schema violation: {err}", file=sys.stderr)
            fail("tokens.json does not conform to schema")
    else:
        fail(f"schema not found: {SCHEMA_PATH}")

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

    # Validate contrastPairs
    contrast_pairs = semantic.get("contrastPairs")
    if not isinstance(contrast_pairs, list) or not contrast_pairs:
        fail("color.semantic must define a non-empty 'contrastPairs' array")
    for i, pair in enumerate(contrast_pairs):
        if not isinstance(pair, dict):
            fail(f"contrastPairs[{i}] must be an object")
        surface_role = pair.get("surface")
        on_role = pair.get("on")
        if not isinstance(surface_role, str) or not isinstance(on_role, str):
            fail(f"contrastPairs[{i}] must define 'surface' and 'on' as strings")
        if surface_role not in semantic["light"]:
            fail(f"contrastPairs[{i}].surface '{surface_role}' is not a semantic role")
        if on_role not in semantic["light"]:
            fail(f"contrastPairs[{i}].on '{on_role}' is not a semantic role")
        threshold = pair.get("threshold")
        if threshold is not None:
            check_number("contrastPairs threshold", f"[{i}]", threshold, "contrastPairs")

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

    # Optional categories.
    for group in ("borderWidth", "iconSize", "opacity", "zIndex"):
        validate_flat_number_map(tokens.get(group), group, required=False)
    validate_layout(tokens.get("layout"))
    validate_flat_number_map(tokens.get("lineHeight"), "lineHeight", required=False)

    # motion
    motion = tokens.get("motion")
    if isinstance(motion, dict):
        duration = motion.get("duration")
        if isinstance(duration, dict):
            for key, value in duration.items():
                check_ident("motion.duration", key, "motion.duration")
                check_number("motion.duration", key, value, "motion.duration")
        easing = motion.get("easing")
        if isinstance(easing, dict):
            for key, value in easing.items():
                check_ident("motion.easing", key, "motion.easing")
                if not isinstance(value, str):
                    fail(f"motion.easing.{key} must be a string")

    # elevation
    elevation = tokens.get("elevation")
    if isinstance(elevation, dict):
        shadow = elevation.get("shadow")
        if isinstance(shadow, dict):
            for key, value in shadow.items():
                check_ident("elevation.shadow", key, "elevation.shadow")
                if not isinstance(value, str):
                    fail(f"elevation.shadow.{key} must be a string")

    # density
    density = tokens.get("density")
    if isinstance(density, dict):
        multipliers = density.get("multipliers")
        if isinstance(multipliers, dict):
            for key, value in multipliers.items():
                check_ident("density.multipliers", key, "density.multipliers")
                check_number("density.multipliers", key, value, "density.multipliers")
        row_height = density.get("rowHeight")
        if isinstance(row_height, dict):
            for key, value in row_height.items():
                check_ident("density.rowHeight", key, "density.rowHeight")
                check_number("density.rowHeight", key, value, "density.rowHeight")

    # hitTarget
    hit_target = tokens.get("hitTarget")
    if isinstance(hit_target, dict):
        for key in ("apple", "web"):
            if key not in hit_target:
                fail(f"hitTarget must define '{key}'")
            check_number("hitTarget", key, hit_target[key], "hitTarget")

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
        line_height = spec.get("lineHeight")
        line_heights = tokens.get("lineHeight")
        if isinstance(line_height, str) and isinstance(line_heights, dict) and line_height not in line_heights:
            fail(f"font.style.{name}.lineHeight references unknown lineHeight {line_height!r}")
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
    add(f"/// {meta['name']} design tokens (v{meta['version']}): colors, spacing, radius, motion, opacity, elevation, z-index, density, hit-targets, layout and typography.")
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
    add("    /// Semantic color pairs (surface / on-*). M3 naming with paired contrast roles.")
    add("    /// Old names are retained as aliases for backward compatibility (D2).")
    add("    public enum Palette {")

    # Emit canonical M3 names.
    for role in light:
        add(
            f"        public static let {role}: Color = "
            f"DokkTheme.dynamicColor(light: {hex_to_u32(light[role])}, dark: {hex_to_u32(dark[role])})"
        )

    # Emit old-name aliases as computed properties.
    alias_added = False
    for old_name, new_name in OLD_NAME_ALIASES.items():
        if new_name in light:
            if not alias_added:
                add("")
                add("        // MARK: Backward-compatible aliases (D2 — migrate to M3 names)")
                alias_added = True
            add(f"        public static var {old_name}: Color {{ DokkTheme.Palette.{new_name} }}")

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

    # borderWidth
    border_width = tokens.get("borderWidth")
    if isinstance(border_width, dict) and border_width:
        add("    /// Stroke widths in points.")
        add("    public enum BorderWidth {")
        for key, value in border_width.items():
            add(f"        public static let {key}: CGFloat = {fmt_num(float(value))}")
        add("    }")
        add("")

    # iconSize
    icon_size = tokens.get("iconSize")
    if isinstance(icon_size, dict) and icon_size:
        add("    /// Standard icon sizes in points.")
        add("    public enum IconSize {")
        for key, value in icon_size.items():
            add(f"        public static let {key}: CGFloat = {fmt_num(float(value))}")
        add("    }")
        add("")

    # motion
    motion = tokens.get("motion")
    if isinstance(motion, dict):
        add("    /// Motion tokens: durations in ms and easing curves.")
        add("    public enum Motion {")
        duration = motion.get("duration")
        if isinstance(duration, dict):
            add("        /// Duration values in milliseconds.")
            add("        public enum Duration {")
            for key, value in duration.items():
                add(f"            public static let {key}: Double = {fmt_num(float(value))}")
            add("        }")
        easing = motion.get("easing")
        if isinstance(easing, dict):
            add("        /// Easing curves as cubic-bezier or named CSS easings.")
            add("        public enum Easing {")
            for key, value in easing.items():
                add(f"            public static let {key}: String = \"{value}\"")
            add("        }")
        add("    }")
        add("")

    # opacity
    opacity = tokens.get("opacity")
    if isinstance(opacity, dict) and opacity:
        add("    /// Opacity tokens for disabled, overlay, and pressed states.")
        add("    public enum Opacity {")
        for key, value in opacity.items():
            add(f"        public static let {key}: Double = {fmt_num(float(value))}")
        add("    }")
        add("")

    # lineHeight
    line_height = tokens.get("lineHeight")
    if isinstance(line_height, dict) and line_height:
        add("    /// Line-height multipliers per font size role.")
        add("    public enum LineHeight {")
        for key, value in line_height.items():
            add(f"        public static let {key}: CGFloat = {fmt_num(float(value))}")
        add("    }")
        add("")

    # elevation
    elevation = tokens.get("elevation")
    if isinstance(elevation, dict):
        shadow = elevation.get("shadow")
        if isinstance(shadow, dict) and shadow:
            add("    /// Elevation tokens: surface-container color hierarchy + minimal shadow CSS strings.")
            add("    public enum Elevation {")
            add("        /// Box-shadow CSS strings for overlay rendering.")
            add("        public enum Shadow {")
            for key, value in shadow.items():
                add(f"            public static let {key}: String = \"{value}\"")
            add("        }")
            add("    }")
            add("")

    # zIndex
    z_index = tokens.get("zIndex")
    if isinstance(z_index, dict) and z_index:
        add("    /// Z-index ordering tokens.")
        add("    public enum ZIndex {")
        for key, value in z_index.items():
            add(f"        public static let {key}: Double = {fmt_num(float(value))}")
        add("    }")
        add("")

    # density
    density = tokens.get("density")
    if isinstance(density, dict):
        add("    /// Density tokens: spacing multipliers and base row heights.")
        add("    public enum Density {")
        multipliers = density.get("multipliers")
        if isinstance(multipliers, dict):
            add("        public enum Multiplier {")
            for key, value in multipliers.items():
                add(f"            public static let {key}: CGFloat = {fmt_num(float(value))}")
            add("        }")
        row_height = density.get("rowHeight")
        if isinstance(row_height, dict):
            add("        public enum RowHeight {")
            for key, value in row_height.items():
                add(f"            public static let {key}: CGFloat = {fmt_num(float(value))}")
            add("        }")
        add("    }")
        add("")

    # hitTarget
    hit_target = tokens.get("hitTarget")
    if isinstance(hit_target, dict):
        add("    /// Minimum interactive hit-target sizes in points/pt.")
        add("    public enum HitTarget {")
        add(f"        public static let apple: CGFloat = {fmt_num(float(hit_target['apple']))}")
        add(f"        public static let web: CGFloat = {fmt_num(float(hit_target['web']))}")
        add("    }")
        add("")

    # layout
    layout = tokens.get("layout")
    if isinstance(layout, dict):
        add("    /// Window, sidebar, content, and breakpoint layout metrics.")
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
        sidebar = layout.get("sidebar")
        if isinstance(sidebar, dict):
            add("        public enum Sidebar {")
            for key in ("minWidth", "maxWidth", "defaultWidth"):
                add(f"            public static let {key}: CGFloat = {fmt_num(float(sidebar[key]))}")
            add("        }")
        content = layout.get("content")
        if isinstance(content, dict):
            add("        public enum Content {")
            add(f"            public static let maxWidth: CGFloat = {fmt_num(float(content['maxWidth']))}")
            add("        }")
        breakpoints = layout.get("breakpoints")
        if isinstance(breakpoints, dict):
            add("        public enum Breakpoint {")
            for key, value in breakpoints.items():
                add(f"            public static let {key}: CGFloat = {fmt_num(float(value))}")
            add("        }")
        add("    }")
        add("")

    add("    // MARK: - Typography")
    add("")
    add("    /// Composed font styles from the token type ramp.")
    add("    /// On Apple platforms, semantic roles resolve to platform text styles")
    add("    /// (macOS body 13pt vs iOS 17pt); code uses fixed sizes for monospace parity.")
    add("    public enum Fonts {")
    for name, spec in font["style"].items():
        apple_style = spec.get("appleTextStyle")
        weight = spec["weight"]
        is_mono = spec.get("family", "system") == "mono"
        if apple_style and not is_mono:
            swift_style = APPLE_TEXT_STYLE_SWIFT.get(apple_style, ".body")
            add(
                f"        public static let {name}: Font = "
                f"Font{swift_style}.weight(.{weight})"
            )
        elif is_mono:
            size = fmt_num(float(font["size"][spec["size"]]))
            add(
                f"        public static let {name}: Font = "
                f".system(size: {size}, weight: .{weight}, design: .monospaced)"
            )
        else:
            size = fmt_num(float(font["size"][spec["size"]]))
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
    add("  /* Semantic colors (light default) — M3 surface/on-* pairs */")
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

    # borderWidth
    border_width = tokens.get("borderWidth")
    if isinstance(border_width, dict) and border_width:
        add("  /* Border widths */")
        for key, value in border_width.items():
            add(f"  --dokk-borderWidth-{key}: {fmt_num(float(value))}px;")
        add("")

    # iconSize
    icon_size = tokens.get("iconSize")
    if isinstance(icon_size, dict) and icon_size:
        add("  /* Icon sizes */")
        for key, value in icon_size.items():
            add(f"  --dokk-iconSize-{key}: {fmt_num(float(value))}px;")
        add("")

    # motion
    motion = tokens.get("motion")
    if isinstance(motion, dict):
        duration = motion.get("duration")
        if isinstance(duration, dict):
            add("  /* Motion durations (ms) */")
            for key, value in duration.items():
                add(f"  --dokk-motion-duration-{key}: {fmt_num(float(value))}ms;")
            add("")
        easing = motion.get("easing")
        if isinstance(easing, dict):
            add("  /* Motion easing curves */")
            for key, value in easing.items():
                add(f"  --dokk-motion-easing-{key}: {value};")
            add("")

    # opacity
    opacity = tokens.get("opacity")
    if isinstance(opacity, dict) and opacity:
        add("  /* Opacity tokens */")
        for key, value in opacity.items():
            add(f"  --dokk-opacity-{key}: {fmt_num(float(value))};")
        add("")

    # lineHeight
    line_height = tokens.get("lineHeight")
    if isinstance(line_height, dict) and line_height:
        add("  /* Line-height multipliers */")
        for key, value in line_height.items():
            add(f"  --dokk-lineHeight-{key}: {fmt_num(float(value))};")
        add("")

    # elevation
    elevation = tokens.get("elevation")
    if isinstance(elevation, dict):
        shadow = elevation.get("shadow")
        if isinstance(shadow, dict) and shadow:
            add("  /* Elevation shadows */")
            for key, value in shadow.items():
                add(f"  --dokk-elevation-shadow-{key}: {value};")
            add("")

    # zIndex
    z_index = tokens.get("zIndex")
    if isinstance(z_index, dict) and z_index:
        add("  /* Z-index ordering */")
        for key, value in z_index.items():
            add(f"  --dokk-zIndex-{key}: {fmt_num(float(value))};")
        add("")

    # density
    density = tokens.get("density")
    if isinstance(density, dict):
        multipliers = density.get("multipliers")
        if isinstance(multipliers, dict):
            add("  /* Density multipliers */")
            for key, value in multipliers.items():
                add(f"  --dokk-density-multiplier-{key}: {fmt_num(float(value))};")
            add("")
        row_height = density.get("rowHeight")
        if isinstance(row_height, dict):
            add("  /* Density row heights */")
            for key, value in row_height.items():
                add(f"  --dokk-density-rowHeight-{key}: {fmt_num(float(value))}px;")
            add("")

    # hitTarget
    hit_target = tokens.get("hitTarget")
    if isinstance(hit_target, dict):
        add("  /* Hit-target floors */")
        add(f"  --dokk-hitTarget-apple: {fmt_num(float(hit_target['apple']))}px;")
        add(f"  --dokk-hitTarget-web: {fmt_num(float(hit_target['web']))}px;")
        add("")

    # layout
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
        sidebar = layout.get("sidebar")
        if isinstance(sidebar, dict):
            add("  /* Sidebar layout metrics */")
            for key in ("minWidth", "maxWidth", "defaultWidth"):
                add(f"  --dokk-layout-sidebar-{key}: {fmt_num(float(sidebar[key]))}px;")
            add("")
        content = layout.get("content")
        if isinstance(content, dict):
            add("  /* Content max-width */")
            add(f"  --dokk-layout-content-maxWidth: {fmt_num(float(content['maxWidth']))}px;")
            add("")
        breakpoints = layout.get("breakpoints")
        if isinstance(breakpoints, dict):
            add("  /* Responsive breakpoints */")
            for key, value in breakpoints.items():
                add(f"  --dokk-layout-breakpoint-{key}: {fmt_num(float(value))}px;")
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
        lh_name = spec.get("lineHeight")
        lh_val = (
            fmt_num(float(tokens["lineHeight"][lh_name]))
            if lh_name and isinstance(tokens.get("lineHeight"), dict) and lh_name in tokens["lineHeight"]
            else "normal"
        )
        add(f"  --dokk-style-{name}: {weight} {size}px/{lh_val} var(--dokk-font-family-{family});")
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
