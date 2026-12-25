#!/usr/bin/env python3
"""Expand/contract lint: flag destructive DDL in crates/dokk-server/migrations/*.sql."""

from __future__ import annotations

import argparse
import re
import sys
from collections.abc import Iterator
from dataclasses import dataclass
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
MIGRATIONS_DIR = REPO_ROOT / "crates" / "dokk-server" / "migrations"
# Highest migration version applied to a deployed database. Committed at first
# deployment (docs/ops-runbook.md); later migrations are then hard-gated.
DEPLOYED_MARKER = REPO_ROOT / "crates" / "dokk-server" / "deployed-migration"
EXCERPT_LIMIT = 100

RULES: tuple[tuple[re.Pattern[str], str, str], ...] = (
    (re.compile(r"\bDROP\s+TABLE\b"), "error", "DROP TABLE"),
    (
        re.compile(
            r"\bALTER\s+TABLE\b.*?\bDROP\s+"
            r"(?!CONSTRAINT\b|DEFAULT\b|EXPRESSION\b|IDENTITY\b|NOT\s+NULL\b)",
            re.S,
        ),
        "error",
        "DROP COLUMN",
    ),
    (re.compile(r"\bALTER\s+(?:COLUMN\s+)?\S+\s+(?:SET\s+DATA\s+)?TYPE\b"), "error", "ALTER COLUMN TYPE"),
    (re.compile(r"\bALTER\s+TABLE\b.*?\bRENAME\b", re.S), "error", "ALTER TABLE RENAME"),
    (re.compile(r"\bDROP\s+CONSTRAINT\b"), "warning", "DROP CONSTRAINT"),
    (re.compile(r"\bDROP\s+INDEX\b"), "warning", "DROP INDEX"),
)


@dataclass(frozen=True)
class Finding:
    path: Path
    line: int
    severity: str
    label: str
    excerpt: str


def fail(message: str) -> None:
    print(f"check-migration-safety: error: {message}", file=sys.stderr)
    sys.exit(1)


def sanitize(sql: str) -> str:
    """Blank comments and quoted literals/identifiers, preserving offsets and newlines."""
    out = list(sql)
    n = len(sql)

    def blank(start: int, end: int) -> None:
        for k in range(start, end):
            if out[k] != "\n":
                out[k] = " "

    i = 0
    while i < n:
        c = sql[i]
        nxt = sql[i + 1] if i + 1 < n else ""
        if c == "-" and nxt == "-":
            j = sql.find("\n", i)
            j = n if j == -1 else j
            blank(i, j)
            i = j
        elif c == "/" and nxt == "*":
            depth, j = 1, i + 2
            while j < n and depth:
                if sql.startswith("/*", j):
                    depth, j = depth + 1, j + 2
                elif sql.startswith("*/", j):
                    depth, j = depth - 1, j + 2
                else:
                    j += 1
            blank(i, j)
            i = j
        elif c in ("'", '"'):
            quote, j = c, i + 1
            while j < n:
                if sql[j] == quote:
                    if j + 1 < n and sql[j + 1] == quote:
                        j += 2
                        continue
                    j += 1
                    break
                j += 1
            blank(i, j)
            i = j
        elif c == "$":
            m = re.match(r"\$(?:[A-Za-z_][A-Za-z0-9_]*)?\$", sql[i:])
            if m:
                tag = m.group(0)
                end = sql.find(tag, i + len(tag))
                j = n if end == -1 else end + len(tag)
                blank(i, j)
                i = j
            else:
                i += 1
        else:
            i += 1
    return "".join(out)


def iter_statements(raw: str, clean: str) -> Iterator[tuple[int, str, str]]:
    start = 0
    for idx, ch in enumerate(clean):
        if ch == ";":
            yield from _statement(raw, clean, start, idx)
            start = idx + 1
    yield from _statement(raw, clean, start, len(clean))


def _statement(raw: str, clean: str, start: int, end: int) -> Iterator[tuple[int, str, str]]:
    span = clean[start:end]
    lead = len(span) - len(span.lstrip())
    trimmed = span.rstrip()
    if not trimmed:
        return
    a, b = start + lead, start + lead + len(trimmed)
    line = clean.count("\n", 0, a) + 1
    yield line, clean[a:b], raw[a:b]


def scan_file(path: Path) -> list[Finding]:
    text = path.read_text(encoding="utf-8")
    clean = sanitize(text)
    findings: list[Finding] = []
    for line, code, raw in iter_statements(text, clean):
        excerpt = " ".join(raw.split())
        if len(excerpt) > EXCERPT_LIMIT:
            excerpt = excerpt[: EXCERPT_LIMIT - 3] + "..."
        for pattern, severity, label in RULES:
            m = pattern.search(code)
            if m:
                findings.append(
                    Finding(path, line + code.count("\n", 0, m.start()), severity, label, excerpt)
                )
    return findings


def version_of(path: Path) -> int:
    prefix = path.name.split("_", 1)[0]
    if not prefix.isdigit():
        fail(f"migration file name must start with a numeric version: {path.name}")
    return int(prefix)


def deployed_version() -> int | None:
    if not DEPLOYED_MARKER.is_file():
        return None
    text = DEPLOYED_MARKER.read_text(encoding="utf-8").strip()
    if not text.isdigit():
        fail(f"{DEPLOYED_MARKER.relative_to(REPO_ROOT).as_posix()} must hold one migration version number")
    return int(text)


def main() -> None:
    parser = argparse.ArgumentParser(
        description="Flag destructive DDL in dokk-server migrations (expand/contract policy)"
    )
    parser.add_argument(
        "--strict",
        action="store_true",
        help="exit 1 if any finding exists, deployed or not",
    )
    args = parser.parse_args()

    rel_dir = MIGRATIONS_DIR.relative_to(REPO_ROOT).as_posix()
    if not MIGRATIONS_DIR.is_dir():
        fail(f"migrations directory not found: {rel_dir}")
    paths = sorted(MIGRATIONS_DIR.glob("*.sql"))
    if not paths:
        fail(f"no .sql migration files found in {rel_dir}")

    findings: list[Finding] = []
    for path in paths:
        findings.extend(scan_file(path))

    for f in findings:
        rel = f.path.relative_to(REPO_ROOT).as_posix()
        print(f"{rel}:{f.line}: {f.severity}: {f.label}: {f.excerpt}")

    errors = sum(1 for f in findings if f.severity == "error")
    warnings = len(findings) - errors
    print(
        f"check-migration-safety: {errors} error(s), {warnings} warning(s) "
        f"across {len(paths)} migration file(s)"
    )
    if args.strict and findings:
        fail("destructive migration operations found (strict expand/contract mode)")
    deployed = deployed_version()
    if deployed is None:
        if findings:
            print("check-migration-safety: nothing deployed yet (no deployed-migration marker); report only")
        return
    if not any(version_of(p) == deployed for p in paths):
        fail(f"deployed-migration names version {deployed}, which is not in {rel_dir}")
    blocked = [f for f in findings if version_of(f.path) > deployed]
    if blocked:
        fail(
            f"{len(blocked)} destructive operation(s) in migrations after deployed version "
            f"{deployed}; split into expand/contract across releases"
        )
    print(f"check-migration-safety: migrations after deployed version {deployed} are expand-only")


if __name__ == "__main__":
    main()
