#!/usr/bin/env python3
"""Hardcoded UI value ratchet gate (D1 — design-system lane).

Detects hardcoded styling values in apple/** Swift files that should use
DokkTheme tokens instead. Patterns detected:

  * Color(.named) / Color(red:… / Color(#… / .foregroundColor(.…)
  * .padding(N) / .padding(.horizontal, N) / .padding(.vertical, N) /
    .padding(Edge.Set, N)
  * .font(.system(size: N))
  * .cornerRadius(N)
  * lineWidth: N
  * .frame(width: N, …) / .frame(minWidth: N, …) — known numeric dimensions
  * VStack(spacing: N) / HStack(spacing: N)
  * Color.clear (special-case: SwiftUI transparency idiom, not a color token)

Theme/, Bindings/, and generated/ are excluded.

Each file gets a violation count. New files have a zero limit; existing
files are grandfathered at their committed count via a JSON baseline
(scripts/ui-tokens-baseline.json). --diff BASE scopes to changed files
(lane gate). --update-baseline re-records current counts (integrator).
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
BASELINE = REPO_ROOT / "scripts" / "ui-tokens-baseline.json"
GLOB = "apple/**/*.swift"
EXCLUDE_PARTS = ("/Theme/", "/Bindings/", "/.build/", "/Binaries/", "/generated/")


# Patterns that indicate a hardcoded styling value (not tokenized).

_PATTERNS: list[tuple[str, re.Pattern[str]]] = [
    # Color(.named) — e.g. Color(.red), Color(red: 0.5, …)
    ("Color(.named)/Color(red:", re.compile(
        r'\bColor\(\.\w+\)|Color\(\s*red\s*:')),
    # Hex color literals
    ("hex color literal", re.compile(
        r'\bColor\(0x[0-9A-Fa-f]{6}\b')),
    # .foregroundColor(.…) — SF Symbols / shape style
    ("foregroundColor(.)", re.compile(
        r'\.foregroundColor\(\s*\.\w+')),
    # .padding(N) — positional (not named token)
    ("padding(N)", re.compile(
        r'\.padding\(\s*\d+(?:\.\d+)?\s*\)')),
    # .padding(.horizontal, N) / .padding(.vertical, N)
    ("directional padding(N)", re.compile(
        r'\.padding\(\s*\.(?:\w+)\s*,\s*\d+(?:\.\d+)?\s*\)')),
    # .font(.system(size: N))
    ("font(.system(size:))", re.compile(
        r'\.font\(\s*\.system\(\s*size\s*:\s*\d+(?:\.\d+)?')),
    # .cornerRadius(N)
    ("cornerRadius(N)", re.compile(
        r'\.cornerRadius\(\s*\d+(?:\.\d+)?\s*\)')),
    # lineWidth: N
    ("lineWidth:", re.compile(
        r'\blineWidth\s*:\s*\d+(?:\.\d+)?')),
    # .frame(…: N) — matches any .frame( with a numeric dimension
    # We exclude .frame(maxWidth: .infinity) etc. by looking for numbers
    ("frame(N)", re.compile(
        r'\.frame\(\s*(?:minWidth|idealWidth|maxWidth|minHeight|idealHeight|'
        r'maxHeight|width|height)\s*:\s*\d+(?:\.\d+)?')),
    # VStack(spacing: N) / HStack(spacing: N)
    ("stack(spacing: N)", re.compile(
        r'\b(?:VStack|HStack|LazyVStack|LazyHStack)\s*\(\s*(?:alignment\s*:\s*\.[\w.]+,\s*)?'
        r'spacing\s*:\s*\d+(?:\.\d+)?')),
    # Color.clear (SwiftUI transparency idiom)
    ("Color.clear", re.compile(
        r'\bColor\.clear\b')),
]


def count_violations(file_text: str) -> int:
    """Count distinct hardcoded-styling hits in a Swift file.

    Each pattern match counts once per line (to avoid double-counting
    compound expressions), and the total is the sum across all patterns.
    """
    lines = file_text.splitlines()
    total = 0
    for _name, pat in _PATTERNS:
        for line in lines:
            if pat.search(line):
                total += 1
    return total


def collect() -> dict[str, int]:
    out: dict[str, int] = {}
    for f in sorted(REPO_ROOT.glob(GLOB)):
        rel = f.relative_to(REPO_ROOT).as_posix()
        if any(x in rel for x in EXCLUDE_PARTS):
            continue
        out[rel] = count_violations(f.read_text(encoding="utf-8", errors="replace"))
    return out


def changed_files(base: str) -> set[str]:
    res = subprocess.run(
        ["git", "diff", "--name-only", f"{base}...HEAD"],
        cwd=REPO_ROOT, capture_output=True, text=True, check=True,
    )
    return {ln for ln in res.stdout.splitlines() if ln}


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument(
        "--update-baseline", action="store_true",
        help="re-record per-file violation counts (integrator)",
    )
    ap.add_argument(
        "--diff", metavar="BASE",
        help="check only files changed vs BASE (lane gate)",
    )
    args = ap.parse_args()

    current = collect()
    if args.update_baseline:
        over = {rel: n for rel, n in current.items() if n > 0}
        BASELINE.write_text(
            json.dumps(over, indent=2, sort_keys=True) + "\n",
            encoding="utf-8",
        )
        nonzero = sum(1 for n in over.values() if n > 0)
        total_violations = sum(over.values())
        print(
            f"check-ui-tokens: baseline updated — "
            f"{nonzero} file(s) with {total_violations} grandfathered violation(s)"
        )
        return

    baseline: dict[str, int] = {}
    if BASELINE.is_file():
        baseline = json.loads(BASELINE.read_text(encoding="utf-8"))

    scope = changed_files(args.diff) if args.diff else set(current)
    problems = []
    for rel, n in sorted(current.items()):
        if rel not in scope:
            continue
        limit = baseline.get(rel, 0)
        if n > limit:
            problems.append(
                f"{rel}: {n} violation(s) > {limit} — "
                f"hardcoded styling must use DokkTheme tokens"
            )
    if problems:
        for msg in problems:
            print(f"check-ui-tokens: FAIL: {msg}", file=sys.stderr)
        sys.exit(1)
    checked = len(scope & set(current))
    print(
        f"check-ui-tokens: OK — {checked} file(s) within token-usage ratchet"
        + ("" if args.diff else f"; {len(current)} tracked")
    )


if __name__ == "__main__":
    main()