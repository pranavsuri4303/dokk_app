#!/usr/bin/env python3
"""Dokk icon catalog generator.

Single source of truth: design/icons/catalog.json plus vendored Lucide SVGs
in design/icons/lucide/. Emits:

  * web/src/lib/icons/catalog.ts
  * apple/DesignSystem/Theme/DokkIconCatalog.swift

stdlib only, byte-stable, --check diffs generated output against disk.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
CATALOG_PATH = REPO_ROOT / "design" / "icons" / "catalog.json"
SVG_DIR = REPO_ROOT / "design" / "icons" / "lucide"
TS_PATH = REPO_ROOT / "web" / "src" / "lib" / "icons" / "catalog.ts"
SWIFT_PATH = REPO_ROOT / "apple" / "DesignSystem" / "Theme" / "DokkIconCatalog.swift"

SUPPORTED = {"path", "circle", "rect", "line", "ellipse"}


def fail(message: str) -> None:
    print(f"gen-icons: error: {message}", file=sys.stderr)
    sys.exit(1)


def local_tag(tag: str) -> str:
    return tag.split("}", 1)[-1]


def attr(el: ET.Element, name: str, default: str | None = None) -> str:
    value = el.attrib.get(name, default)
    if value is None:
        fail(f"missing {name} on <{local_tag(el.tag)}>")
    return value


def parse_svg(path: Path) -> list[dict[str, str]]:
    try:
        root = ET.fromstring(path.read_text(encoding="utf-8"))
    except ET.ParseError as exc:
        fail(f"{path.name}: {exc}")
    nodes: list[dict[str, str]] = []
    for child in list(root):
        tag = local_tag(child.tag)
        if tag not in SUPPORTED:
            fail(f"{path.name}: unsupported <{tag}>")
        if tag == "path":
            nodes.append({"t": "path", "d": attr(child, "d")})
        elif tag == "circle":
            nodes.append(
                {
                    "t": "circle",
                    "cx": attr(child, "cx"),
                    "cy": attr(child, "cy"),
                    "r": attr(child, "r"),
                }
            )
        elif tag == "rect":
            rx = child.attrib.get("rx") or child.attrib.get("ry") or "0"
            ry = child.attrib.get("ry") or rx
            nodes.append(
                {
                    "t": "rect",
                    "x": attr(child, "x", "0"),
                    "y": attr(child, "y", "0"),
                    "width": attr(child, "width"),
                    "height": attr(child, "height"),
                    "rx": rx,
                    "ry": ry,
                }
            )
        elif tag == "line":
            nodes.append(
                {
                    "t": "line",
                    "x1": attr(child, "x1"),
                    "y1": attr(child, "y1"),
                    "x2": attr(child, "x2"),
                    "y2": attr(child, "y2"),
                }
            )
        else:
            nodes.append(
                {
                    "t": "ellipse",
                    "cx": attr(child, "cx"),
                    "cy": attr(child, "cy"),
                    "rx": attr(child, "rx"),
                    "ry": attr(child, "ry"),
                }
            )
    if not nodes:
        fail(f"{path.name}: no drawable nodes")
    return nodes


def load_catalog() -> tuple[dict, list[tuple[str, str, list[dict[str, str]]]]]:
    catalog = json.loads(CATALOG_PATH.read_text(encoding="utf-8"))
    icons = catalog.get("icons")
    if not isinstance(icons, dict) or not icons:
        fail("catalog.json missing icons")
    rows: list[tuple[str, str, list[dict[str, str]]]] = []
    for name, lucide in icons.items():
        svg = SVG_DIR / f"{lucide}.svg"
        if not svg.is_file():
            fail(f"missing vendored SVG {svg.relative_to(REPO_ROOT)}")
        rows.append((name, lucide, parse_svg(svg)))
    return catalog, rows


PRINT_WIDTH = 80
IDENT_RE = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*$")


def ts_literal(value: str) -> str:
    return json.dumps(value, ensure_ascii=True)


def ts_key(name: str) -> str:
    return name if IDENT_RE.match(name) else ts_literal(name)


def ts_object_inline(node: dict[str, str]) -> str:
    fields = ", ".join(f"{key}: {ts_literal(val)}" for key, val in node.items())
    return "{ " + fields + " }"


def ts_object_lines(node: dict[str, str], indent: str) -> list[str]:
    inline = ts_object_inline(node)
    if len(indent) + len(inline) + 1 <= PRINT_WIDTH:
        return [f"{indent}{inline},"]
    lines = [f"{indent}{{"]
    for key, val in node.items():
        lines.append(f"{indent}    {key}: {ts_literal(val)},")
    lines.append(f"{indent}}},")
    return lines


def emit_ts(rows: list[tuple[str, str, list[dict[str, str]]]]) -> str:
    names = [name for name, _, _ in rows]
    lines = [
        "export type DokkIconName =",
        *[f"    | {ts_literal(name)}" for name in names[:-1]],
        f"    | {ts_literal(names[-1])};",
        "",
        "export type DokkIconNode =",
        '    | { t: "path"; d: string }',
        '    | { t: "circle"; cx: string; cy: string; r: string }',
        "    | {",
        '          t: "rect";',
        "          x: string;",
        "          y: string;",
        "          width: string;",
        "          height: string;",
        "          rx: string;",
        "          ry: string;",
        "      }",
        '    | { t: "line"; x1: string; y1: string; x2: string; y2: string }',
        '    | { t: "ellipse"; cx: string; cy: string; rx: string; ry: string };',
        "",
        "export const dokkIconNodes: Record<DokkIconName, DokkIconNode[]> = {",
    ]
    for name, _, nodes in rows:
        key = ts_key(name)
        if len(nodes) == 1:
            inline = ts_object_inline(nodes[0])
            one = f"    {key}: [{inline}],"
            if len(one) <= PRINT_WIDTH:
                lines.append(one)
                continue
        lines.append(f"    {key}: [")
        for node in nodes:
            lines.extend(ts_object_lines(node, "        "))
        lines.append("    ],")
    lines.append("};")
    lines.append("")
    return "\n".join(lines)


def swift_num(value: str) -> str:
    number = float(value)
    if number.is_integer():
        return str(int(number))
    return repr(number)


def emit_swift_node(node: dict[str, str]) -> str:
    kind = node["t"]
    if kind == "path":
        return f".path({json.dumps(node['d'])})"
    if kind == "circle":
        return (
            f".circle(cx: {swift_num(node['cx'])}, cy: {swift_num(node['cy'])}, "
            f"r: {swift_num(node['r'])})"
        )
    if kind == "rect":
        return (
            f".rect(x: {swift_num(node['x'])}, y: {swift_num(node['y'])}, "
            f"width: {swift_num(node['width'])}, height: {swift_num(node['height'])}, "
            f"rx: {swift_num(node['rx'])}, ry: {swift_num(node['ry'])})"
        )
    if kind == "line":
        return (
            f".line(x1: {swift_num(node['x1'])}, y1: {swift_num(node['y1'])}, "
            f"x2: {swift_num(node['x2'])}, y2: {swift_num(node['y2'])})"
        )
    return (
        f".ellipse(cx: {swift_num(node['cx'])}, cy: {swift_num(node['cy'])}, "
        f"rx: {swift_num(node['rx'])}, ry: {swift_num(node['ry'])})"
    )


def emit_swift(rows: list[tuple[str, str, list[dict[str, str]]]]) -> str:
    lines = [
        "import CoreGraphics",
        "",
        "public enum DokkIconName: String, CaseIterable, Sendable, Hashable {",
    ]
    for name, _, _ in rows:
        lines.append(f"    case {name}")
    lines.extend(
        [
            "}",
            "",
            "public enum DokkIconNode: Sendable, Hashable {",
            "    case path(String)",
            "    case circle(cx: CGFloat, cy: CGFloat, r: CGFloat)",
            "    case rect(x: CGFloat, y: CGFloat, width: CGFloat, height: CGFloat, rx: CGFloat, ry: CGFloat)",
            "    case line(x1: CGFloat, y1: CGFloat, x2: CGFloat, y2: CGFloat)",
            "    case ellipse(cx: CGFloat, cy: CGFloat, rx: CGFloat, ry: CGFloat)",
            "}",
            "",
            "public enum DokkIconCatalog {",
            "    public static func nodes(for name: DokkIconName) -> [DokkIconNode] {",
            "        switch name {",
        ]
    )
    for name, _, nodes in rows:
        rendered = ", ".join(emit_swift_node(node) for node in nodes)
        lines.append(f"        case .{name}:")
        lines.append(f"            return [{rendered}]")
    lines.extend(
        [
            "        }",
            "    }",
            "}",
            "",
        ]
    )
    return "\n".join(lines)


def write_or_check(path: Path, contents: str, check: bool) -> bool:
    encoded = contents if contents.endswith("\n") else contents + "\n"
    if check:
        current = path.read_text(encoding="utf-8") if path.is_file() else ""
        if current != encoded:
            print(f"gen-icons: stale {path.relative_to(REPO_ROOT)}", file=sys.stderr)
            return False
        return True
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(encoded, encoding="utf-8")
    return True


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    _, rows = load_catalog()
    ok_ts = write_or_check(TS_PATH, emit_ts(rows), args.check)
    ok_swift = write_or_check(SWIFT_PATH, emit_swift(rows), args.check)
    if args.check and not (ok_ts and ok_swift):
        return 1
    if not args.check:
        print(f"gen-icons: wrote {len(rows)} icons")
    return 0


if __name__ == "__main__":
    sys.exit(main())
