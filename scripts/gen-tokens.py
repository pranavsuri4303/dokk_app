#!/usr/bin/env python3
"""Dokk design-token generator.

Single source of truth: design/tokens.json. Emits two generated artifacts:

  * apple/DesignSystem/Theme/DokkTheme.swift  — SwiftUI theme (colors, spacing, radius, fonts)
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
SWIFT_PATH = REPO_ROOT / "apple" / "DesignSystem" / "Theme" / "DokkTheme.swift"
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
    if not isinstance(value, str) or (not HEX_RE.match(value) and value != "transparent"):
        fail(f"{kind} '{key}' in {where} must be a lowercase hex string #RRGGBB (or 'transparent'), got {value!r}")


def check_number(kind: str, key: str, value: object, where: str) -> float:
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        fail(f"{kind} '{key}' in {where} must be a number, got {value!r}")
    return float(value)


def fmt_num(value: float) -> str:
    if value == int(value):
        return str(int(value))
    return repr(value)


_UNITLESS_METRIC_KEYS = {
    "widthRatio",
    "maxWidthRatio",
    "maxWidthCap",
    "maxRatio",
    "defaultRatio",
}


def css_metric(key: str, value: float) -> str:
    rendered = fmt_num(value)
    if key in _UNITLESS_METRIC_KEYS or key.endswith("Ratio") or key.endswith("Cap"):
        return rendered
    return f"{rendered}px"


def hex_to_u32(value: str) -> str:
    return f"0x{value[1:].upper()}"


# ── minimal JSON Schema validator (stdlib-only) ──────────────────────────


def validate_schema_instance(schema: object, instance: object, path: str = "$") -> list[str]:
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
            return errors

    if isinstance(instance, dict):
        for req_key in schema.get("required", []):
            if req_key not in instance:
                _err(f"missing required property '{req_key}'")
        mins = schema.get("minProperties")
        if isinstance(mins, int) and len(instance) < mins:
            _err(f"expected at least {mins} properties, got {len(instance)}")
        pn = schema.get("propertyNames")
        if isinstance(pn, dict) and "pattern" in pn:
            pn_re = re.compile(pn["pattern"])
            for k in instance:
                if not pn_re.match(str(k)):
                    _err(f"property name '{k}' does not match pattern '{pn['pattern']}'")
        props = schema.get("properties")
        if isinstance(props, dict):
            for prop_key, prop_schema in props.items():
                if prop_key in instance:
                    sub_errors = validate_schema_instance(prop_schema, instance[prop_key], f"{path}.{prop_key}")
                    errors.extend(sub_errors)
        ap = schema.get("additionalProperties")
        if ap is False:
            allowed = set(props.keys()) if isinstance(props, dict) else set()
            for k in instance:
                if k not in allowed:
                    _err(f"additional property '{k}' not allowed")
        pat = schema.get("pattern")
        if isinstance(pat, str) and isinstance(instance, str):
            if not re.compile(pat).match(instance):
                _err(f"value '{instance}' does not match pattern '{pat}'")
        enum_vals = schema.get("enum")
        if isinstance(enum_vals, list):
            if instance not in enum_vals:
                _err(f"value {instance!r} not in enum {enum_vals}")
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


# ── alias map ────────────────────────────────────────────────────────────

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

APPLE_TEXT_STYLE_SWIFT: dict[str, str] = {
    "caption": ".caption",
    "body": ".body",
    "headline": ".headline",
    "title2": ".title2",
    "title": ".title",
    "largeTitle": ".largeTitle",
}


def validate_flat_number_map(section: object, label: str, required: bool = True) -> None:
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
        for field in ("minWidth", "maxWidth", "defaultWidth", "collapsedWidth"):
            if field not in sidebar:
                fail(f"layout.sidebar must define '{field}'")
            check_number("layout.sidebar", field, sidebar[field], "layout.sidebar")
    content = layout.get("content")
    if isinstance(content, dict):
        for field in ("minWidth", "maxWidth", "widthRatio"):
            if field not in content:
                fail(f"layout.content must define '{field}'")
            check_number("layout.content", field, content[field], "layout.content")
    breakpoints = layout.get("breakpoints")
    if isinstance(breakpoints, dict):
        for key, value in breakpoints.items():
            check_ident("layout.breakpoints", key, "layout.breakpoints")
            check_number("layout.breakpoints", key, value, "layout.breakpoints")
    settings = layout.get("settings")
    if isinstance(settings, dict):
        for field in ("width", "height", "navWidth", "navItemHeight"):
            if field not in settings:
                fail(f"layout.settings must define '{field}'")
            check_number("layout.settings", field, settings[field], "layout.settings")
    for group, fields in (
        ("frame", ("centerMin", "handleHit", "drawerReserve")),
        ("rightbar", ("minWidth", "maxRatio", "defaultRatio", "tabStripHeight")),
        (
            "composer",
            (
                "sideClearance",
                "sideClearanceEmbedded",
                "dockInset",
                "cardExtra",
                "stackGap",
                "textMaxHeight",
                "heightFallback",
                "fade",
            ),
        ),
    ):
        block = layout.get(group)
        if isinstance(block, dict):
            for field in fields:
                if field not in block:
                    fail(f"layout.{group} must define '{field}'")
                check_number(f"layout.{group}", field, block[field], f"layout.{group}")


def load_tokens() -> dict:
    if not TOKENS_PATH.is_file():
        fail(f"token source not found: {TOKENS_PATH}")
    try:
        tokens = json.loads(TOKENS_PATH.read_text(encoding="utf-8"))
    except json.JSONDecodeError as exc:
        fail(f"{TOKENS_PATH} is not valid JSON: {exc}")
    if not isinstance(tokens, dict):
        fail("tokens.json must be a JSON object")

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

    # Validate component colors (optional)
    component_colors = color.get("component")
    if isinstance(component_colors, dict):
        if "light" not in component_colors or "dark" not in component_colors:
            fail("color.component must define 'light' and 'dark' if present")
        if list(component_colors["light"].keys()) != list(component_colors["dark"].keys()):
            fail("color.component.light and color.component.dark must define the same role names, in the same order")
        for mode in ("light", "dark"):
            for role, value in component_colors[mode].items():
                check_ident("component color role", role, f"color.component.{mode}")
                check_hex("component color", role, value, f"color.component.{mode}")

    themes = color.get("themes")
    if themes is not None:
        if not isinstance(themes, dict) or len(themes) < 5:
            fail("color.themes must define at least five named dark themes")
        dark_roles = list(semantic["dark"].keys())
        comp_roles = list(component_colors["dark"].keys()) if isinstance(component_colors, dict) else []
        for theme_id, theme in themes.items():
            check_ident("theme", theme_id, "color.themes")
            if not isinstance(theme, dict):
                fail(f"color.themes.{theme_id} must be an object")
            label = theme.get("label")
            if not isinstance(label, str) or not label:
                fail(f"color.themes.{theme_id}.label must be a non-empty string")
            theme_sem = theme.get("semantic")
            theme_comp = theme.get("component")
            if not isinstance(theme_sem, dict) or list(theme_sem.keys()) != dark_roles:
                fail(f"color.themes.{theme_id}.semantic must match color.semantic.dark role names, in the same order")
            if not isinstance(theme_comp, dict) or list(theme_comp.keys()) != comp_roles:
                fail(f"color.themes.{theme_id}.component must match color.component.dark role names, in the same order")
            for role, value in theme_sem.items():
                check_hex("theme semantic color", role, value, f"color.themes.{theme_id}.semantic")
            for role, value in theme_comp.items():
                check_hex("theme component color", role, value, f"color.themes.{theme_id}.component")
            theme_font = theme.get("font")
            if theme_font is not None:
                if not isinstance(theme_font, dict):
                    fail(f"color.themes.{theme_id}.font must be an object")
                families = tokens.get("font", {}).get("family", {})
                for key in ("ui", "mono"):
                    family = theme_font.get(key)
                    if not isinstance(family, str) or family not in families:
                        fail(f"color.themes.{theme_id}.font.{key} must name a font.family key")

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
    for group in ("borderWidth", "iconSize", "opacity", "zIndex"):
        validate_flat_number_map(tokens.get(group), group, required=False)
    validate_layout(tokens.get("layout"))
    validate_flat_number_map(tokens.get("lineHeight"), "lineHeight", required=False)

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
        spring = motion.get("spring")
        if isinstance(spring, dict):
            for key, value in spring.items():
                check_ident("motion.spring", key, "motion.spring")
                if not isinstance(value, dict):
                    fail(f"motion.spring.{key} must be an object")
                for field in ("response", "dampingFraction"):
                    if field not in value:
                        fail(f"motion.spring.{key} must define '{field}'")
                    check_number("motion.spring", f"{key}.{field}", value[field], f"motion.spring.{key}")

    elevation = tokens.get("elevation")
    if isinstance(elevation, dict):
        shadow = elevation.get("shadow")
        if isinstance(shadow, dict):
            for key, value in shadow.items():
                check_ident("elevation.shadow", key, "elevation.shadow")
                if not isinstance(value, str):
                    fail(f"elevation.shadow.{key} must be a string")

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

    hit_target = tokens.get("hitTarget")
    if isinstance(hit_target, dict):
        for key in ("apple", "mac", "web"):
            if key not in hit_target:
                fail(f"hitTarget must define '{key}'")
            check_number("hitTarget", key, hit_target[key], "hitTarget")

    control_size = tokens.get("controlSize")
    if not isinstance(control_size, dict):
        fail("tokens.json must define a 'controlSize' object")
    default_size = control_size.get("default")
    if default_size not in ("xs", "sm", "md", "lg"):
        fail("controlSize.default must be one of xs, sm, md, lg")
    font_styles = tokens.get("font", {}).get("style", {})
    for size_name in ("xs", "sm", "md", "lg"):
        spec = control_size.get(size_name)
        if not isinstance(spec, dict):
            fail(f"controlSize.{size_name} must be an object")
        for field in ("height", "paddingX", "paddingY", "icon"):
            check_number(f"controlSize.{size_name}", field, spec.get(field), f"controlSize.{size_name}")
        font_name = spec.get("font")
        if font_name not in font_styles:
            fail(f"controlSize.{size_name}.font references unknown style {font_name!r}")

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

    # Validate component anatomy (optional)
    comp_anatomy = tokens.get("component")
    if isinstance(comp_anatomy, dict):
        for comp_name, comp_spec in comp_anatomy.items():
            check_ident("component", comp_name, "component")
            if not isinstance(comp_spec, dict):
                fail(f"component.{comp_name} must be an object")
            for key, value in comp_spec.items():
                check_ident(f"component.{comp_name}", key, f"component.{comp_name}")
                if isinstance(value, bool) or not isinstance(value, (int, float, str)):
                    fail(f"component.{comp_name}.{key} must be a number or string, got {value!r}")

    corner_shape = tokens.get("cornerShape")
    if corner_shape is not None:
        if not isinstance(corner_shape, dict):
            fail("tokens.json 'cornerShape' must be an object")
        for field in ("surface", "round"):
            value = corner_shape.get(field)
            if not isinstance(value, str) or not value:
                fail(f"cornerShape.{field} must be a non-empty string")

    return tokens


# ── Swift emitter ────────────────────────────────────────────────────────


def _swift_comp_color(cname: str, value: str, light: dict, dark: dict) -> str:
    if value == "transparent":
        return f"        public static let {cname}: Color = .clear"
    return (
        f"        public static let {cname}: Color = "
        f"DokkTheme.dynamicColor(light: {hex_to_u32(light[cname])}, dark: {hex_to_u32(dark[cname])})"
    )


def render_swift(tokens: dict) -> str:
    meta = tokens["meta"]
    semantic = tokens["color"]["semantic"]
    light = semantic["light"]
    dark = semantic["dark"]
    font = tokens["font"]
    motion = tokens.get("motion")
    comp_colors = tokens["color"].get("component")
    comp_anatomy = tokens.get("component")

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

    for role in light:
        add(
            f"        public static let {role}: Color = "
            f"DokkTheme.dynamicColor(light: {hex_to_u32(light[role])}, dark: {hex_to_u32(dark[role])})"
        )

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

    border_width = tokens.get("borderWidth")
    if isinstance(border_width, dict) and border_width:
        add("    /// Stroke widths in points.")
        add("    public enum BorderWidth {")
        for key, value in border_width.items():
            add(f"        public static let {key}: CGFloat = {fmt_num(float(value))}")
        add("    }")
        add("")

    icon_size = tokens.get("iconSize")
    if isinstance(icon_size, dict) and icon_size:
        add("    /// Standard icon sizes in points.")
        add("    public enum IconSize {")
        for key, value in icon_size.items():
            add(f"        public static let {key}: CGFloat = {fmt_num(float(value))}")
        add("    }")
        add("")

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
        spring = motion.get("spring")
        if isinstance(spring, dict):
            add("        /// Spring configurations for spring animations.")
            add("        public enum Spring {")
            for key, spec in spring.items():
                r = fmt_num(float(spec["response"]))
                d = fmt_num(float(spec["dampingFraction"]))
                add(f"            public static let {key}Response: Double = {r}")
                add(f"            public static let {key}Damping: Double = {d}")
            add("        }")
        add("    }")
        add("")

    opacity = tokens.get("opacity")
    if isinstance(opacity, dict) and opacity:
        add("    /// Opacity tokens for disabled, overlay, and pressed states.")
        add("    public enum Opacity {")
        for key, value in opacity.items():
            add(f"        public static let {key}: Double = {fmt_num(float(value))}")
        add("    }")
        add("")

    line_height = tokens.get("lineHeight")
    if isinstance(line_height, dict) and line_height:
        add("    /// Line-height multipliers per font size role.")
        add("    public enum LineHeight {")
        for key, value in line_height.items():
            add(f"        public static let {key}: CGFloat = {fmt_num(float(value))}")
        add("    }")
        add("")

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

    z_index = tokens.get("zIndex")
    if isinstance(z_index, dict) and z_index:
        add("    /// Z-index ordering tokens.")
        add("    public enum ZIndex {")
        for key, value in z_index.items():
            add(f"        public static let {key}: Double = {fmt_num(float(value))}")
        add("    }")
        add("")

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

    hit_target = tokens.get("hitTarget")
    if isinstance(hit_target, dict):
        add("    /// Minimum interactive hit-target sizes in points/pt.")
        add("    public enum HitTarget {")
        add(f"        public static let apple: CGFloat = {fmt_num(float(hit_target['apple']))}")
        add(f"        public static let mac: CGFloat = {fmt_num(float(hit_target['mac']))}")
        add(f"        public static let web: CGFloat = {fmt_num(float(hit_target['web']))}")
        add("    }")
        add("")

    control_size = tokens.get("controlSize")
    if isinstance(control_size, dict):
        add("    /// Compact control metrics. Default size is controlSize.default.")
        add("    public enum ControlSize {")
        add(f"        public static let `default`: String = \"{control_size['default']}\"")
        add("        public struct Spec: Sendable {")
        add("            public let height: CGFloat")
        add("            public let paddingX: CGFloat")
        add("            public let paddingY: CGFloat")
        add("            public let icon: CGFloat")
        add("            public let font: String")
        add("        }")
        for size_name in ("xs", "sm", "md", "lg"):
            spec = control_size[size_name]
            add(f"        public static let {size_name} = Spec(")
            add(f"            height: {fmt_num(float(spec['height']))},")
            add(f"            paddingX: {fmt_num(float(spec['paddingX']))},")
            add(f"            paddingY: {fmt_num(float(spec['paddingY']))},")
            add(f"            icon: {fmt_num(float(spec['icon']))},")
            add(f"            font: \"{spec['font']}\"")
            add("        )")
        add("        public static func spec(named name: String) -> Spec {")
        add("            switch name {")
        add("            case \"xs\": return xs")
        add("            case \"md\": return md")
        add("            case \"lg\": return lg")
        add("            default: return sm")
        add("            }")
        add("        }")
        add("    }")
        add("")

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
            for key in ("minWidth", "maxWidth", "defaultWidth", "collapsedWidth"):
                add(f"            public static let {key}: CGFloat = {fmt_num(float(sidebar[key]))}")
            add("        }")
        content = layout.get("content")
        if isinstance(content, dict):
            add("        public enum Content {")
            for key in ("minWidth", "maxWidth", "widthRatio"):
                add(f"            public static let {key}: CGFloat = {fmt_num(float(content[key]))}")
            add("        }")
        frame = layout.get("frame")
        if isinstance(frame, dict):
            add("        public enum Frame {")
            for key in ("centerMin", "handleHit", "drawerReserve"):
                add(f"            public static let {key}: CGFloat = {fmt_num(float(frame[key]))}")
            add("        }")
        rightbar = layout.get("rightbar")
        if isinstance(rightbar, dict):
            add("        public enum Rightbar {")
            for key in ("minWidth", "maxRatio", "defaultRatio", "tabStripHeight"):
                add(f"            public static let {key}: CGFloat = {fmt_num(float(rightbar[key]))}")
            add("        }")
        composer = layout.get("composer")
        if isinstance(composer, dict):
            add("        public enum Composer {")
            for key in (
                "sideClearance",
                "sideClearanceEmbedded",
                "dockInset",
                "cardExtra",
                "stackGap",
                "textMaxHeight",
                "heightFallback",
                "fade",
            ):
                add(f"            public static let {key}: CGFloat = {fmt_num(float(composer[key]))}")
            add("        }")
        breakpoints = layout.get("breakpoints")
        if isinstance(breakpoints, dict):
            add("        public enum Breakpoint {")
            for key, value in breakpoints.items():
                add(f"            public static let {key}: CGFloat = {fmt_num(float(value))}")
            add("        }")
        settings = layout.get("settings")
        if isinstance(settings, dict):
            add("        public enum Settings {")
            for key in ("width", "height", "navWidth", "navItemHeight"):
                add(f"            public static let {key}: CGFloat = {fmt_num(float(settings[key]))}")
            add("        }")
        add("    }")
        add("")

    corner_shape = tokens.get("cornerShape")
    if isinstance(corner_shape, dict) and corner_shape:
        add("    /// Corner-curve tokens. Apple uses continuous curvature as the surface approximation.")
        add("    public enum CornerShape {")
        for key, value in corner_shape.items():
            add(f"        public static let {key}: String = \"{value}\"")
        add("    }")
        add("")

    add("    // MARK: - Typography")
    add("")
    add("    /// Composed font styles from the token type ramp.")
    add("    /// On Apple platforms, semantic roles resolve to platform text styles.")
    add("    /// Code font uses Font.custom(\"JetBrains Mono\", size:) — register the font")
    add("    /// in your app bundle (ATSApplicationFontsPath) or via CTFontManager at startup.")
    add("    public enum Fonts {")
    for name, spec in font["style"].items():
        apple_style = spec.get("appleTextStyle")
        weight = spec["weight"]
        is_mono = spec.get("family", "system") == "mono"
        if apple_style and not is_mono:
            swift_style = APPLE_TEXT_STYLE_SWIFT.get(apple_style, ".body")
            add(f"        public static let {name}: Font = Font{swift_style}.weight(.{weight})")
        elif is_mono:
            size = fmt_num(float(font["size"][spec["size"]]))
            add(f"        public static let {name}: Font = Font.custom(\"JetBrains Mono\", size: {size}).weight(.{weight})")
        else:
            size = fmt_num(float(font["size"][spec["size"]]))
            add(f"        public static let {name}: Font = .system(size: {size}, weight: .{weight})")
    add("    }")
    add("}")

    add("")
    add("public extension Font {")
    for name in font["style"]:
        add(f"    static var dokk{name[0].upper()}{name[1:]}: Font {{ DokkTheme.Fonts.{name} }}")
    add("}")

    # Component colors
    if isinstance(comp_colors, dict) and comp_colors.get("light") and comp_colors.get("dark"):
        comp_light = comp_colors["light"]
        comp_dark = comp_colors["dark"]
        add("")
        add("// MARK: - Component Colors (v3)")
        add("")
        add("/// Component-level color tokens consuming semantic roles.")
        add("/// 'transparent' values resolve to Color.clear.")
        add("public enum ComponentColors {")
        for role in comp_light:
            add(_swift_comp_color(role, comp_light[role], comp_light, comp_dark))
        add("}")

    # Component anatomy
    if isinstance(comp_anatomy, dict):
        add("")
        add("// MARK: - Component Anatomy (v3)")
        add("")
        add("/// Component anatomy specs: sizes, padding, radii, font references.")
        add("/// String values name token keys (e.g. \"md\" → DokkTheme.Radius.md);")
        add("/// numeric values are points/pt.")
        add("public enum Component {")
        for comp_name, comp_spec in comp_anatomy.items():
            pascal = comp_name[0].upper() + comp_name[1:]
            if pascal.isidentifier():
                inner_name = pascal
            else:
                inner_name = f"_{comp_name}"
            add(f"    public enum {inner_name}: @unchecked Sendable {{")
            for key, value in comp_spec.items():
                if isinstance(value, (int, float)):
                    add(f"        public static let {key}: CGFloat = {fmt_num(float(value))}")
                else:
                    add(f"        public static let {key}: String = \"{value}\"")
            add("    }")
        add("}")

    # Spring animation extensions
    if isinstance(motion, dict) and isinstance(motion.get("spring"), dict):
        spring_data = motion["spring"]
        add("")
        add("// MARK: - Spring Animation Extensions (v3)")
        add("")
        add("public extension Animation {")
        for key, spec in spring_data.items():
            r = fmt_num(float(spec["response"]))
            d = fmt_num(float(spec["dampingFraction"]))
            cap = key[0].upper() + key[1:]
            add(f"    /// {key}: response {r}s, dampingFraction {d}")
            add(f"    static var dokk{cap}: Animation {{")
            add(f"        .spring(response: {r}, dampingFraction: {d})")
            add(f"    }}")
        add("}")

    add("")
    return "\n".join(out)


# ── CSS emitter ──────────────────────────────────────────────────────────


def _css_role(name: str) -> str:
    """Convert camelCase to kebab-case."""
    result: list[str] = []
    for ch in name:
        if ch.isupper() and result:
            result.append("-")
            result.append(ch.lower())
        else:
            result.append(ch.lower())
    return "".join(result)


def render_css(tokens: dict) -> str:
    meta = tokens["meta"]
    semantic = tokens["color"]["semantic"]
    font = tokens["font"]
    motion = tokens.get("motion")
    comp_colors = tokens["color"].get("component")
    comp_anatomy = tokens.get("component")

    out: list[str] = []
    add = out.append

    add("/* GENERATED by scripts/gen-tokens.py — DO NOT EDIT BY HAND. */")
    add(f"/* Source of truth: design/tokens.json ({meta['name']} v{meta['version']}). */")
    add(f"/* {meta['name']} design tokens — Regenerate with: make tokens */")
    add("")
    add("/* Bundled fonts (OFL — see design/fonts/) */")
    add("@font-face {")
    add("  font-family: 'Inter';")
    add("  src: url('/fonts/Inter-Variable.ttf') format('truetype-variations');")
    add("  font-weight: 100 900;")
    add("  font-style: oblique 0deg 12deg;")
    add("  font-display: swap;")
    add("}")
    add("@font-face {")
    add("  font-family: 'JetBrains Mono';")
    add("  src: url('/fonts/JetBrainsMono-Regular.ttf') format('truetype');")
    add("  font-weight: 400;")
    add("  font-style: normal;")
    add("  font-display: swap;")
    add("}")
    add("@font-face {")
    add("  font-family: 'JetBrains Mono';")
    add("  src: url('/fonts/JetBrainsMono-Bold.ttf') format('truetype');")
    add("  font-weight: 700;")
    add("  font-style: normal;")
    add("  font-display: swap;")
    add("}")
    add("@font-face {")
    add("  font-family: 'Vazirmatn';")
    add("  src: url('/fonts/Vazirmatn-Variable.ttf') format('truetype-variations');")
    add("  font-weight: 100 900;")
    add("  font-style: normal;")
    add("  font-display: swap;")
    add("}")
    add("@font-face {")
    add("  font-family: 'Montserrat';")
    add("  src: url('/fonts/Montserrat-Variable.ttf') format('truetype-variations');")
    add("  font-weight: 100 900;")
    add("  font-style: normal;")
    add("  font-display: swap;")
    add("}")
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

    border_width = tokens.get("borderWidth")
    if isinstance(border_width, dict) and border_width:
        add("  /* Border widths */")
        for key, value in border_width.items():
            add(f"  --dokk-borderWidth-{key}: {fmt_num(float(value))}px;")
        add("")

    icon_size = tokens.get("iconSize")
    if isinstance(icon_size, dict) and icon_size:
        add("  /* Icon sizes */")
        for key, value in icon_size.items():
            add(f"  --dokk-iconSize-{key}: {fmt_num(float(value))}px;")
        add("")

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
        spring = motion.get("spring")
        if isinstance(spring, dict):
            add("  /* Spring parameters */")
            for key, spec in spring.items():
                add(f"  --dokk-motion-spring-{key}-response: {fmt_num(float(spec['response']))};")
                add(f"  --dokk-motion-spring-{key}-damping: {fmt_num(float(spec['dampingFraction']))};")
            add("")

    opacity = tokens.get("opacity")
    if isinstance(opacity, dict) and opacity:
        add("  /* Opacity tokens */")
        for key, value in opacity.items():
            add(f"  --dokk-opacity-{key}: {fmt_num(float(value))};")
        add("")

    line_height = tokens.get("lineHeight")
    if isinstance(line_height, dict) and line_height:
        add("  /* Line-height multipliers */")
        for key, value in line_height.items():
            add(f"  --dokk-lineHeight-{key}: {fmt_num(float(value))};")
        add("")

    elevation = tokens.get("elevation")
    if isinstance(elevation, dict):
        shadow = elevation.get("shadow")
        if isinstance(shadow, dict) and shadow:
            add("  /* Elevation shadows */")
            for key, value in shadow.items():
                add(f"  --dokk-elevation-shadow-{key}: {value};")
            add("")

    z_index = tokens.get("zIndex")
    if isinstance(z_index, dict) and z_index:
        add("  /* Z-index ordering */")
        for key, value in z_index.items():
            add(f"  --dokk-zIndex-{key}: {fmt_num(float(value))};")
        add("")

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

    hit_target = tokens.get("hitTarget")
    if isinstance(hit_target, dict):
        add("  /* Hit-target floors */")
        add(f"  --dokk-hitTarget-apple: {fmt_num(float(hit_target['apple']))}px;")
        add(f"  --dokk-hitTarget-mac: {fmt_num(float(hit_target['mac']))}px;")
        add(f"  --dokk-hitTarget-web: {fmt_num(float(hit_target['web']))}px;")
        add("")

    control_size = tokens.get("controlSize")
    if isinstance(control_size, dict):
        add("  /* Control sizes */")
        add(f"  --dokk-controlSize-default: {control_size['default']};")
        for size_name in ("xs", "sm", "md", "lg"):
            spec = control_size[size_name]
            add(f"  --dokk-controlSize-{size_name}-height: {fmt_num(float(spec['height']))}px;")
            add(f"  --dokk-controlSize-{size_name}-padding-x: {fmt_num(float(spec['paddingX']))}px;")
            add(f"  --dokk-controlSize-{size_name}-padding-y: {fmt_num(float(spec['paddingY']))}px;")
            add(f"  --dokk-controlSize-{size_name}-icon: {fmt_num(float(spec['icon']))}px;")
            add(f"  --dokk-controlSize-{size_name}-font: {spec['font']};")
        add("")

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
            for key in ("minWidth", "maxWidth", "defaultWidth", "collapsedWidth"):
                add(f"  --dokk-layout-sidebar-{key}: {css_metric(key, float(sidebar[key]))};")
            add("")
        content = layout.get("content")
        if isinstance(content, dict):
            add("  /* Content width clamp */")
            for key in ("minWidth", "maxWidth", "widthRatio"):
                add(f"  --dokk-layout-content-{key}: {css_metric(key, float(content[key]))};")
            add("")
        frame = layout.get("frame")
        if isinstance(frame, dict):
            add("  /* Frame layout metrics */")
            for key in ("centerMin", "handleHit", "drawerReserve"):
                add(f"  --dokk-layout-frame-{key}: {css_metric(key, float(frame[key]))};")
            add("")
        rightbar = layout.get("rightbar")
        if isinstance(rightbar, dict):
            add("  /* Rightbar layout metrics */")
            for key in ("minWidth", "maxRatio", "defaultRatio", "tabStripHeight"):
                add(f"  --dokk-layout-rightbar-{key}: {css_metric(key, float(rightbar[key]))};")
            add("")
        composer_layout = layout.get("composer")
        if isinstance(composer_layout, dict):
            add("  /* Composer layout metrics */")
            for key in (
                "sideClearance",
                "sideClearanceEmbedded",
                "dockInset",
                "cardExtra",
                "stackGap",
                "textMaxHeight",
                "heightFallback",
                "fade",
            ):
                add(f"  --dokk-layout-composer-{key}: {css_metric(key, float(composer_layout[key]))};")
            add("")
        breakpoints = layout.get("breakpoints")
        if isinstance(breakpoints, dict):
            add("  /* Responsive breakpoints */")
            for key, value in breakpoints.items():
                add(f"  --dokk-layout-breakpoint-{key}: {fmt_num(float(value))}px;")
            add("")
        settings = layout.get("settings")
        if isinstance(settings, dict):
            add("  /* Settings modal layout metrics */")
            for key in ("width", "height", "navWidth", "navItemHeight"):
                add(f"  --dokk-layout-settings-{key}: {fmt_num(float(settings[key]))}px;")
            add("")

    corner_shape = tokens.get("cornerShape")
    if isinstance(corner_shape, dict) and corner_shape:
        add("  /* Corner shape */")
        for key, value in corner_shape.items():
            add(f"  --dokk-cornerShape-{key}: {value};")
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
    add("")

    # Component colors (light)
    if isinstance(comp_colors, dict) and comp_colors.get("light"):
        add("  /* Component colors (light) */")
        for role, value in comp_colors["light"].items():
            css_role = _css_role(role)
            if value == "transparent":
                add(f"  --dokk-comp-{css_role}: transparent;")
            else:
                add(f"  --dokk-comp-{css_role}: {value};")
        add("")

    # Component anatomy
    if isinstance(comp_anatomy, dict):
        add("  /* Component anatomy */")
        for comp_name, comp_spec in comp_anatomy.items():
            for key, value in comp_spec.items():
                css_role = _css_role(key)
                if isinstance(value, (int, float)):
                    add(f"  --dokk-component-{comp_name}-{css_role}: {css_metric(key, float(value))};")
                else:
                    add(f"  --dokk-component-{comp_name}-{css_role}: {value};")
        add("")

    add("}")
    add("")

    def emit_dark_vars(semantic_map: dict, comp_map: dict | None, indent: str) -> None:
        add(f"{indent}/* Semantic colors (dark) */")
        for role, value in semantic_map.items():
            add(f"{indent}--dokk-semantic-{role}: {value};")
        if isinstance(comp_map, dict) and comp_map:
            add("")
            add(f"{indent}/* Component colors (dark) */")
            for role, value in comp_map.items():
                css_role = _css_role(role)
                if value == "transparent":
                    add(f"{indent}--dokk-comp-{css_role}: transparent;")
                else:
                    add(f"{indent}--dokk-comp-{css_role}: {value};")

    add("@media (prefers-color-scheme: dark) {")
    add("  :root {")
    emit_dark_vars(semantic["dark"], comp_colors.get("dark") if isinstance(comp_colors, dict) else None, "    ")
    add("  }")
    add("}")
    add("")
    add(":root.dark {")
    emit_dark_vars(semantic["dark"], comp_colors.get("dark") if isinstance(comp_colors, dict) else None, "  ")
    add("}")
    add("")

    themes = tokens["color"].get("themes")
    families = tokens["font"]["family"]
    if isinstance(themes, dict):
        for theme_id, theme in themes.items():
            add(f':root.dark[data-theme="{theme_id}"] {{')
            emit_dark_vars(theme["semantic"], theme.get("component"), "  ")
            theme_font = theme.get("font")
            if isinstance(theme_font, dict):
                ui = theme_font.get("ui")
                mono = theme_font.get("mono")
                if isinstance(ui, str) and ui in families:
                    add(f"  --dokk-font-family-system: {families[ui]};")
                    add(f"  --dokk-font-family-inter: {families[ui]};")
                if isinstance(mono, str) and mono in families:
                    add(f"  --dokk-font-family-mono: {families[mono]};")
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