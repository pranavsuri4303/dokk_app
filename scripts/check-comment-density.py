#!/usr/bin/env python3
"""TD-2 gate 3: comment-density ratchet (feeds TD-1).

Ratio = comment lines / (comment + code lines), blank lines excluded. Existing
bloat is TD-1 (a dedicated refactor pass), so the gate ratchets instead of
flat-thresholding: a file may not exceed its recorded baseline (+0.02 slack),
and NEW files must be <= 0.30 (lean style rule, _invariants.md). The TD-1 pass
lowers baselines via --update-baseline; the gate then holds the gain.

stdlib only; mirrors gen-contract.py conventions. Generated code (DokkTheme,
Bindings) is excluded. --diff BASE checks only files changed vs BASE (lane
gate); --report lists the worst offenders as the TD-1 worklist.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
BASELINE = REPO_ROOT / "scripts" / "comment-density-baseline.json"
NEW_FILE_MAX = 0.30
SLACK = 0.02
EXCLUDE = {
    "apple/DesignSystem/Theme/DokkTheme.swift",
    "apple/DesignSystem/Theme/DokkIconCatalog.swift",
}
GLOBS = ("crates/**/*.rs", "apple/Shared/**/*.swift", "apple/DesignSystem/**/*.swift",
         "apple/Bridge/**/*.swift",
         "apple/macOS/**/*.swift", "apple/iOS/**/*.swift",
         "apple/GalleryMac/**/*.swift", "apple/GalleryiOS/**/*.swift",
         "apple/Tests/**/*.swift")


def density(path: Path) -> tuple[int, int]:
    comm = code = 0
    in_block = False
    for ln in path.read_text(encoding="utf-8", errors="replace").splitlines():
        s = ln.strip()
        if not s:
            continue
        if in_block:
            comm += 1
            if "*/" in s:
                in_block = False
            continue
        if s.startswith("/*"):
            comm += 1
            if "*/" not in s:
                in_block = True
            continue
        if s.startswith("//"):
            comm += 1
            continue
        code += 1
    return comm, code


def collect() -> dict[str, float]:
    out: dict[str, float] = {}
    for pat in GLOBS:
        for f in sorted(REPO_ROOT.glob(pat)):
            rel = f.relative_to(REPO_ROOT).as_posix()
            if rel in EXCLUDE or "/target/" in rel or "/Bindings/" in rel or "/.build/" in rel:
                continue
            comm, code = density(f)
            if code:  # doc-only pointer modules have no ratio to measure
                out[rel] = round(comm / (comm + code), 3)
    return out


def changed_files(base: str) -> set[str]:
    res = subprocess.run(["git", "diff", "--name-only", f"{base}...HEAD"],
                         cwd=REPO_ROOT, capture_output=True, text=True, check=True)
    return {ln for ln in res.stdout.splitlines() if ln}


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--update-baseline", action="store_true", help="rewrite baseline from current code (integrator)")
    ap.add_argument("--diff", metavar="BASE", help="check only files changed vs BASE (lane gate)")
    ap.add_argument("--report", type=int, metavar="N", help="print the N worst offenders (TD-1 worklist)")
    args = ap.parse_args()

    current = collect()
    if args.update_baseline:
        BASELINE.write_text(json.dumps(current, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        print(f"check-comment-density: baseline updated ({len(current)} files)")
        return
    if args.report:
        for rel, r in sorted(current.items(), key=lambda kv: -kv[1])[:args.report]:
            print(f"  {r:.2f}  {rel}")
        return

    baseline: dict[str, float] = {}
    if BASELINE.is_file():
        baseline = json.loads(BASELINE.read_text(encoding="utf-8"))
    scope = changed_files(args.diff) if args.diff else set(current)
    problems = []
    for rel, r in sorted(current.items()):
        if rel not in scope:
            continue
        if rel in baseline:
            if r > baseline[rel] + SLACK:
                problems.append(f"{rel}: {r:.2f} > baseline {baseline[rel]:.2f} (+{SLACK}) — lean the new comments (TD-1 ratchet)")
        elif r > NEW_FILE_MAX:
            problems.append(f"{rel}: {r:.2f} > {NEW_FILE_MAX} new-file max — why over what, no restated signatures")
    if problems:
        for msg in problems:
            print(f"check-comment-density: FAIL: {msg}", file=sys.stderr)
        sys.exit(1)
    print(f"check-comment-density: OK — {len(scope & set(current))} file(s) within ratchet"
          + ("" if args.diff else f"; {len(current)} tracked"))


if __name__ == "__main__":
    main()
