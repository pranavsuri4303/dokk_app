#!/usr/bin/env python3
"""Phase R gate: one public component per Swift UI file (atomic UI).

Counts non-private View / ObservableObject / @Observable type declarations
per file. New files: at most 1. Today's multi-component files are
grandfathered at their committed count and may not grow; splits lower the
baseline via --update-baseline (integrator). --diff BASE scopes to changed
files (lane gate); --report lists the split worklist. Tests and generated
code are exempt. stdlib only; mirrors check-comment-density.py.
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
BASELINE = REPO_ROOT / "scripts" / "ui-atomicity-baseline.json"
GLOBS = ("apple/Shared/**/*.swift", "apple/DesignSystem/**/*.swift",
         "apple/Bridge/**/*.swift",
         "apple/macOS/**/*.swift", "apple/iOS/**/*.swift",
         "apple/GalleryMac/**/*.swift", "apple/GalleryiOS/**/*.swift")
EXCLUDE = {
    "apple/DesignSystem/Theme/DokkTheme.swift",
    "apple/DesignSystem/Theme/DokkIconCatalog.swift",
}
EXCLUDE_PARTS = ("/Bindings/", "/.build/", "/Binaries/")

ATTR_LINE = re.compile(r"^\s*@[\w.]+(?:\([^)]*\))?\s*$")
DECL = re.compile(r"^\s*((?:@[\w.]+(?:\([^)]*\))?\s+)*)"
                  r"((?:(?:public|internal|open|private|fileprivate|final)\s+)*)"
                  r"(struct|class|enum|actor)\s+([A-Za-z_]\w*)(.*)$")


def strip_comments(text: str) -> str:
    text = re.sub(r"/\*.*?\*/", "", text, flags=re.S)
    return re.sub(r"//[^\n]*", "", text)


def components(text: str) -> set[str]:
    """Names of non-private component types declared in a Swift file."""
    lines = strip_comments(text).splitlines()
    names: set[str] = set()
    pending: list[str] = []
    i = 0
    while i < len(lines):
        ln = lines[i]
        if ATTR_LINE.match(ln):
            pending.append(ln.strip())
            i += 1
            continue
        m = DECL.match(ln)
        if m:
            attrs, access, _kind, name, rest = m.groups()
            clause, j = rest, i
            while "{" not in clause and j + 1 < len(lines) and j - i < 6:
                j += 1
                clause += " " + lines[j]
            is_public = "private" not in access and "fileprivate" not in access
            is_component = bool(re.search(r"\b(?:View|ObservableObject)\b", clause.split("{")[0])) \
                or "@Observable" in " ".join(pending) + " " + attrs
            if is_public and is_component:
                names.add(name)
            pending = []
            i = j + 1
            continue
        if ln.strip():
            pending = []
        i += 1
    return names


def collect() -> dict[str, int]:
    out: dict[str, int] = {}
    for pat in GLOBS:
        for f in sorted(REPO_ROOT.glob(pat)):
            rel = f.relative_to(REPO_ROOT).as_posix()
            if rel in EXCLUDE or any(x in rel for x in EXCLUDE_PARTS):
                continue
            out[rel] = len(components(f.read_text(encoding="utf-8", errors="replace")))
    return out


def changed_files(base: str) -> set[str]:
    res = subprocess.run(["git", "diff", "--name-only", f"{base}...HEAD"],
                         cwd=REPO_ROOT, capture_output=True, text=True, check=True)
    return {ln for ln in res.stdout.splitlines() if ln}


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--update-baseline", action="store_true",
                    help="re-record multi-component counts (integrator, after splits)")
    ap.add_argument("--diff", metavar="BASE", help="check only files changed vs BASE (lane gate)")
    ap.add_argument("--report", action="store_true", help="list multi-component files (split worklist)")
    args = ap.parse_args()

    current = collect()
    if args.update_baseline:
        over = {rel: n for rel, n in current.items() if n > 1}
        BASELINE.write_text(json.dumps(over, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        print(f"check-ui-atomicity: baseline updated ({len(over)} grandfathered file(s))")
        return
    if args.report:
        for rel, n in sorted(current.items(), key=lambda kv: -kv[1]):
            if n > 1:
                print(f"  {n} components  {rel}")
        return

    baseline: dict[str, int] = {}
    if BASELINE.is_file():
        baseline = json.loads(BASELINE.read_text(encoding="utf-8"))
    scope = changed_files(args.diff) if args.diff else set(current)
    problems = []
    for rel, n in sorted(current.items()):
        if rel not in scope:
            continue
        limit = baseline.get(rel, 1)
        if n > limit:
            problems.append(f"{rel}: {n} public components > {limit} — one component per file (Phase R)")
    if problems:
        for msg in problems:
            print(f"check-ui-atomicity: FAIL: {msg}", file=sys.stderr)
        sys.exit(1)
    print(f"check-ui-atomicity: OK — {len(scope & set(current))} file(s) within atomicity ratchet"
          + ("" if args.diff else f"; {len(current)} tracked"))


if __name__ == "__main__":
    main()
