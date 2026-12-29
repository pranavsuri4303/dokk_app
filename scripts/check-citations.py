#!/usr/bin/env python3
"""TD-2 gate 1: validate every contract x-source citation against vendor source.

Deterministic checks (P7): cited file exists in the SHA-pinned vendor submodule,
every cited line number is in range and non-empty, the pin matches, and a
parenthetical identifier right after a file:line citation appears within the
cited range (±3 lines for decorator/def drift). Semantic "does the evidence
support the claim" stays with LLM review — this gate catches fabricated,
circular, and drifted citations before review ever reads them.

stdlib only; mirrors gen-contract.py conventions. SKIP (exit 0) when the vendor
submodule is absent (CI runs submodules:false); lanes and the merge train run
with vendor initialized, so every merge is validated locally.
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
DOMAINS_DIR = REPO_ROOT / "docs" / "api" / "domains"
VENDOR = REPO_ROOT / "vendor" / "open-webui"

# One left-to-right pass: file.py:123[-456][,789] tokens update the current file;
# bare ":397-403" continuation refs resolve against the file mentioned just before.
TOKEN = re.compile(
    r"(?P<file>[A-Za-z0-9_./@-]+\.(?:py|svelte|ts|js|json|md|toml|rs|css)):(?P<fspec>\d+(?:[-,]\d+)*)"
    r"|(?<![A-Za-z0-9_.]):(?P<bspec>\d+(?:[-,]\d+)*)(?![0-9])"
)
IDENT_PAREN = re.compile(r"^\s*\(([A-Za-z_][A-Za-z0-9_]*)(?:\)|,)")
# DeepSeek Harness design references for the Dokk-native agentic surface. DSH is a
# design reference (not vendored), so these citations are validated for shape at
# authoring time and skipped here — vendor immutability cannot vouch for them.
DSH_RE = re.compile(r"dsh@[0-9A-Za-z._-]+\s+[^;\n]*")
RANGE_TOLERANCE = 3


def fail(msg: str) -> None:
    print(f"check-citations: FAIL: {msg}", file=sys.stderr)


def line_nums(spec: str) -> list[int]:
    nums: list[int] = []
    for part in spec.split(","):
        if "-" in part:
            a, b = part.split("-", 1)
            nums.extend(range(int(a), int(b) + 1))
        else:
            nums.append(int(part))
    return nums


def resolve_file(raw: str) -> Path | None:
    """Resolve a cited path against the vendor tree (root or backend/open_webui)."""
    p = raw.removeprefix("vendor/open-webui/")
    p = re.sub(r"^vendor/open-webui@[0-9a-f]+\s+", "", p)
    for base in (VENDOR, VENDOR / "backend" / "open_webui"):
        cand = base / p
        if cand.is_file():
            return cand
    # Docs cite bare basenames ("Chat.svelte:6268"); accept a unique match.
    hits = [q for q in VENDOR.rglob(Path(p).name) if q.is_file()]
    if len(hits) == 1:
        return hits[0]
    return None


def check_spec(where: str, label: str, spec: str, lines: list[str], problems: list[str]) -> list[int]:
    nums = line_nums(spec)
    # Ranges: bounds only (blank lines inside a range are normal code).
    # Single-line citations: the cited line must carry non-empty evidence.
    bad = [n for n in nums if n < 1 or n > len(lines)]
    if "-" not in spec and "," not in spec:
        bad += [n for n in nums if 1 <= n <= len(lines) and not lines[n - 1].strip()]
    if bad:
        problems.append(f"{where}: {label}:{spec} — out-of-range/empty lines {sorted(set(bad))[:6]} (file has {len(lines)})")
    return nums


def check_value(where: str, value: str, lines_cache: dict[Path, list[str]], problems: list[str]) -> None:
    dsh_present = bool(DSH_RE.search(value))
    value = DSH_RE.sub("", value)
    tokens = list(TOKEN.finditer(value))
    if not any(m.group("file") for m in tokens):
        if dsh_present or re.search(r"live[- ]observ|Lane[- ]1\.6|recorded live", value, re.I):
            return  # R3 permits DSH design references and recorded live observations in lieu of vendor lines
        problems.append(f"{where}: no vendor file:line citation and no live-observation marker: {value[:90]!r}")
        return
    cur_file: Path | None = None
    cur_raw = ""
    for m in tokens:
        if m.group("file"):
            raw, spec = m.group("file"), m.group("fspec")
            if raw.endswith(".rs") and not raw.startswith("vendor/"):
                problems.append(f"{where}: circular citation to Dokk code ({raw}:{spec}) — cite vendor source or a live observation")
                cur_file = None
                continue
            cur_file, cur_raw = resolve_file(raw), raw
            if cur_file is None:
                problems.append(f"{where}: cited file not found in vendor: {raw}")
                continue
            if cur_file not in lines_cache:
                lines_cache[cur_file] = cur_file.read_text(encoding="utf-8", errors="replace").splitlines()
            lines = lines_cache[cur_file]
            nums = check_spec(where, cur_raw, spec, lines, problems)
            ident = IDENT_PAREN.match(value[m.end():m.end() + 80])
            # Only snake_case/CONSTANT names are code identifiers; single English
            # words in parens ("(present)", "(absent)") are prose — skip them.
            if ident and nums and "_" in ident.group(1):
                name = ident.group(1)
                lo = max(0, min(nums) - 1 - RANGE_TOLERANCE)
                hi = min(len(lines), max(nums) + RANGE_TOLERANCE)
                if not any(name in ln for ln in lines[lo:hi]):
                    problems.append(f"{where}: {cur_raw}:{spec} — identifier {name!r} not found in cited range (±{RANGE_TOLERANCE})")
        elif cur_file is not None:
            check_spec(where, f"{cur_raw} (cont.)", m.group("bspec"), lines_cache[cur_file], problems)


def scan_docs(lines_cache: dict[Path, list[str]], problems: list[str]) -> int:
    """Validate VENDOR file:line citations in docs/**.md (UC-10 class:
    out-of-range lines caught mechanically, before LLM review). Vendor is
    SHA-pinned, so these citations are stable ground truth. Dated historical
    records (audits, analyses, retros) are excluded — their refs were
    verified against the tree at writing time. Repo-tree citations drift
    with refactors and stay with the lane gates."""
    historical = re.compile(
        r"docs/plans/(audit|architecture-analysis|dsh-port-research|dsh-tokens-mapping|smart-subagents)(\.|-)"
        r"|docs/process/retro-|docs/spikes/"
    )
    total = 0
    for p in sorted((REPO_ROOT / "docs").rglob("*.md")):
        rel = p.relative_to(REPO_ROOT).as_posix()
        if historical.search(rel):
            continue
        text = p.read_text(encoding="utf-8", errors="replace")
        text = DSH_RE.sub("", text)
        for m in TOKEN.finditer(text):
            if not m.group("file"):
                continue  # bare continuation refs in prose are ambiguous; skip
            raw, spec = m.group("file"), m.group("fspec")
            if raw.startswith(("crates/", "apple/", "scripts/", "design/", "docs/")):
                continue  # repo-tree citation: lane gates own these
            if (REPO_ROOT / raw).is_file():
                continue  # repo-root file (SPEC.md class), not vendor
            cand = resolve_file(raw)
            if cand is None:
                problems.append(f"{rel}: cited file not found in vendor (or ambiguous basename): {raw}")
                continue
            if cand not in lines_cache:
                lines_cache[cand] = cand.read_text(encoding="utf-8", errors="replace").splitlines()
            total += 1
            check_spec(rel, raw, spec, lines_cache[cand], problems)
    return total


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--domains", nargs="*", help="limit to these domain slices (default: all)")
    ap.add_argument("--skip-docs", action="store_true", help="slices only (legacy behavior)")
    args = ap.parse_args()

    if not (VENDOR / ".git").exists():
        print("check-citations: SKIP — vendor submodule absent (dev-only reference; CI runs submodules:false)")
        return
    head = subprocess.run(["git", "-C", str(VENDOR), "rev-parse", "HEAD"],
                          capture_output=True, text=True, check=True).stdout.strip()

    problems: list[str] = []
    lines_cache: dict[Path, list[str]] = {}
    total = 0
    paths = sorted(DOMAINS_DIR.glob("*.json"))
    if args.domains:
        paths = [p for p in paths if p.stem in args.domains]
    for p in paths:
        data = json.loads(p.read_text(encoding="utf-8"))

        def walk(node, trail: str) -> None:
            nonlocal total
            if isinstance(node, dict):
                for k, v in node.items():
                    if k == "x-source" and isinstance(v, str):
                        total += 1
                        pin = re.search(r"vendor/open-webui@([0-9a-f]+)", v)
                        if pin and not head.startswith(pin.group(1)):
                            problems.append(f"{p.stem}{trail}: pin @{pin.group(1)} != vendor HEAD {head[:10]}")
                        check_value(f"{p.stem}{trail}", v, lines_cache, problems)
                    else:
                        walk(v, f"{trail}.{k}" if trail else k)
            elif isinstance(node, list):
                for i, x in enumerate(node):
                    walk(x, f"{trail}[{i}]")

        walk(data, "")

    doc_total = 0 if args.skip_docs else scan_docs(lines_cache, problems)

    if problems:
        for msg in problems:
            fail(msg)
        print(f"check-citations: {len(problems)} problem(s) across {total} slice + {doc_total} doc citations", file=sys.stderr)
        sys.exit(1)
    print(f"check-citations: OK — {total} slice + {doc_total} doc citations resolve against vendor {head[:10]}")


if __name__ == "__main__":
    main()
