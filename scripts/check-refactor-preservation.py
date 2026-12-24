#!/usr/bin/env python3
"""Refactor-lane gate: production code identity across a move/split (P7).

For refactor/* lanes the behavior-preservation proof is mechanical: strip
comments and #[cfg(test)] items, normalize whitespace, compare old -> new.
Doc trims pass; any code delta fails. Pure-wiring files (only use/mod
statements — re-export stubs) are exempt. Test preservation stays with
nextest counts + reviewer judgment: extracted test files may gain imports.

Usage:
  check-refactor-preservation.py --base main --pairs old=new,old=new
  (repo-relative paths; old read from --base, new from the working tree)

stdlib only; mirrors check-module-deps.py conventions.
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent


def strip_code(text: str) -> str:
    """Remove comments and #[cfg(test)] items; keep strings/chars verbatim."""
    out: list[str] = []
    i, n = 0, len(text)
    while i < n:
        c = text[i]
        if text.startswith("//", i):
            j = text.find("\n", i)
            i = n if j < 0 else j
        elif text.startswith("/*", i):
            depth, j = 1, i + 2
            while j < n and depth:
                if text.startswith("/*", j):
                    depth += 1
                    j += 2
                elif text.startswith("*/", j):
                    depth -= 1
                    j += 2
                else:
                    j += 1
            i = j
        elif (c == "r" and i + 1 < n and text[i + 1] in '"#'
              and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] == "_"))):
            # raw string r"..." / r#"..."# / r##"..."##
            hashes = 0
            j = i + 1
            while j < n and text[j] == "#":
                hashes += 1
                j += 1
            if j < n and text[j] == '"':
                j += 1
                closer = '"' + "#" * hashes
                end = text.find(closer, j)
                end = n if end < 0 else end + len(closer)
                out.append(text[i:end])
                i = end
            else:
                out.append(c)
                i += 1
        elif c in '"b' and (c == '"' or text.startswith('b"', i)):
            start = i + (2 if c == "b" else 1)
            j = start
            while j < n:
                if text[j] == "\\":
                    j += 2
                elif text[j] == '"':
                    j += 1
                    break
                else:
                    j += 1
            out.append(text[i:j])
            i = j
        elif c == "'":
            # char literal or lifetime: consume escapes; lifetimes end at ident
            j = i + 1
            if j < n and text[j] == "\\":
                j += 2
                while j < n and text[j] != "'":
                    j += 1
                j += 1
                out.append(text[i:j])
                i = j
            elif j + 1 < n and text[j + 1] == "'":
                out.append(text[i:j + 2])
                i = j + 2
            else:
                out.append(c)
                i += 1
        else:
            out.append(c)
            i += 1
    code = "".join(out)
    # Drop #[cfg(test)] items: inline `mod tests { ... }` blocks and
    # `#[cfg(test)] mod tests;` declarations (brace-matched, string-aware
    # enough for test modules — strings inside were preserved above).
    while True:
        m = re.search(r"#\[cfg\(test\)\]\s*(?:pub\s+)?mod\s+\w+\s*", code)
        if not m:
            break
        j = m.end()
        if j < len(code) and code[j] == "{":
            depth, k = 1, j + 1
            while k < len(code) and depth:
                if code[k] == "{":
                    depth += 1
                elif code[k] == "}":
                    depth -= 1
                k += 1
            code = code[:m.start()] + code[k:]
        else:
            k = code.find(";", j)
            k = len(code) if k < 0 else k + 1
            code = code[:m.start()] + code[k:]
    return " ".join(code.split())


WIRING_STMT = re.compile(r"(?:pub\s+)?(?:use|mod)\s+[^;]+;")


def is_wiring(code: str) -> bool:
    return not WIRING_STMT.sub("", code).strip()


def base_text(base: str, path: str) -> str:
    r = subprocess.run(["git", "show", f"{base}:{path}"], cwd=REPO_ROOT,
                       capture_output=True, text=True)
    if r.returncode:
        raise SystemExit(f"check-refactor-preservation: FAIL: {path} absent at {base}")
    return r.stdout


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--base", required=True, help="base ref (old side)")
    ap.add_argument("--pairs", required=True,
                    help="comma-separated old=new path pairs (new side = working tree)")
    args = ap.parse_args()

    problems: list[str] = []
    checked = exempt = 0
    for pair in args.pairs.split(","):
        old, _, new = pair.partition("=")
        old, new = old.strip(), new.strip()
        if not old or not new:
            problems.append(f"malformed pair {pair!r} (want old=new)")
            continue
        new_path = REPO_ROOT / new
        if not new_path.is_file():
            problems.append(f"{new}: missing in working tree")
            continue
        a = strip_code(base_text(args.base, old))
        b = strip_code(new_path.read_text(encoding="utf-8"))
        if is_wiring(b):
            exempt += 1
            print(f"  exempt (wiring stub): {new}")
            continue
        checked += 1
        if a != b:
            k = next((i for i in range(min(len(a), len(b))) if a[i] != b[i]),
                     min(len(a), len(b)))
            problems.append(
                f"{old} -> {new}: CODE DELTA at normalized offset {k}\n"
                f"    old: …{a[max(0, k - 60):k + 80]}…\n"
                f"    new: …{b[max(0, k - 60):k + 80]}…")

    if problems:
        for msg in problems:
            print(f"check-refactor-preservation: FAIL: {msg}", file=sys.stderr)
        sys.exit(1)
    print(f"check-refactor-preservation: OK — {checked} pair(s) code-identical, "
          f"{exempt} wiring stub(s) exempt")


if __name__ == "__main__":
    main()
