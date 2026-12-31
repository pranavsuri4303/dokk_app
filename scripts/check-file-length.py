#!/usr/bin/env python3
"""Phase R gate: file-length ratchet (scope-2026-12-23-full-stack.md).

Caps: Rust production 400, Rust tests 500, Swift views 200, Swift other 300.
Over-cap files are grandfathered at their committed baseline and may not
grow; under-cap files are governed by the cap. --update-baseline re-measures
after splits (integrator); --diff BASE scopes to changed files (lane gate);
--report N lists the split worklist. stdlib only; mirrors
check-comment-density.py. Generated code (DokkTheme, Bindings) is exempt.
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
BASELINE = REPO_ROOT / "scripts" / "file-length-baseline.json"
GLOBS = ("crates/**/*.rs", "apple/Shared/**/*.swift", "apple/DesignSystem/**/*.swift",
         "apple/Bridge/**/*.swift",
         "apple/macOS/**/*.swift", "apple/iOS/**/*.swift",
         "apple/GalleryMac/**/*.swift", "apple/GalleryiOS/**/*.swift",
         "apple/Tests/**/*.swift")
EXCLUDE = {
    "apple/DesignSystem/Theme/DokkTheme.swift",
    "apple/DesignSystem/Theme/DokkIconCatalog.swift",
}
EXCLUDE_PARTS = ("/target/", "/Bindings/", "/.build/", "/Binaries/")
CAPS = {"rust": 400, "rust-test": 500, "swift-view": 200, "swift": 300}
# A View conformance in a type/extension declaration makes it a view file.
SWIFT_VIEW = re.compile(r"\b(?:struct|class|enum|extension)\s+\w+\s*:[^{]*\bView\b")


def strip_comments(text: str) -> str:
    text = re.sub(r"/\*.*?\*/", "", text, flags=re.S)
    return re.sub(r"//[^\n]*", "", text)


def kind(rel: str, text: str) -> str:
    name = Path(rel).name
    if rel.endswith(".rs"):
        if ("/tests/" in rel or name.endswith("_tests.rs") or name == "tests.rs"
                or name.startswith("test_")):
            return "rust-test"
        return "rust"
    return "swift-view" if SWIFT_VIEW.search(strip_comments(text)) else "swift"


def collect() -> dict[str, tuple[int, int]]:
    """rel -> (line count, cap) for every tracked source file."""
    out: dict[str, tuple[int, int]] = {}
    for pat in GLOBS:
        for f in sorted(REPO_ROOT.glob(pat)):
            rel = f.relative_to(REPO_ROOT).as_posix()
            if rel in EXCLUDE or any(x in rel for x in EXCLUDE_PARTS):
                continue
            text = f.read_text(encoding="utf-8", errors="replace")
            out[rel] = (len(text.splitlines()), CAPS[kind(rel, text)])
    return out


def changed_files(base: str) -> set[str]:
    res = subprocess.run(["git", "diff", "--name-only", f"{base}...HEAD"],
                         cwd=REPO_ROOT, capture_output=True, text=True, check=True)
    return {ln for ln in res.stdout.splitlines() if ln}


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--update-baseline", action="store_true",
                    help="re-measure grandfathered caps (integrator, after splits)")
    ap.add_argument("--diff", metavar="BASE", help="check only files changed vs BASE (lane gate)")
    ap.add_argument("--report", type=int, metavar="N", help="print the N worst over-cap offenders")
    args = ap.parse_args()

    current = collect()
    if args.update_baseline:
        over = {rel: n for rel, (n, cap) in current.items() if n > cap}
        BASELINE.write_text(json.dumps(over, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        print(f"check-file-length: baseline updated ({len(over)} grandfathered file(s))")
        return
    if args.report:
        over = sorted(((n - cap, n, cap, rel) for rel, (n, cap) in current.items() if n > cap),
                      reverse=True)
        for delta, n, cap, rel in over[:args.report]:
            print(f"  {n:5d} / {cap}  (+{delta:4d})  {rel}")
        return

    baseline: dict[str, int] = {}
    if BASELINE.is_file():
        baseline = json.loads(BASELINE.read_text(encoding="utf-8"))
    scope = changed_files(args.diff) if args.diff else set(current)
    problems = []
    for rel, (n, cap) in sorted(current.items()):
        if rel not in scope:
            continue
        limit = max(cap, baseline.get(rel, 0))
        if n > limit:
            why = f"grandfathered baseline {limit}" if limit > cap else f"cap {cap}"
            problems.append(f"{rel}: {n} > {why} — split, don't grow (Phase R ratchet)")
    if problems:
        for msg in problems:
            print(f"check-file-length: FAIL: {msg}", file=sys.stderr)
        sys.exit(1)
    print(f"check-file-length: OK — {len(scope & set(current))} file(s) within ratchet"
          + ("" if args.diff else f"; {len(current)} tracked"))


if __name__ == "__main__":
    main()
