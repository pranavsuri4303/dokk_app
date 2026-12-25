#!/usr/bin/env python3
"""Fail when agent instruction files drift from the tree.

Checks that root AGENTS.md exists, every nested card it lists exists, every
workspace crate/app has a card, CLAUDE.md and README point at AGENTS.md,
relative markdown links in those cards resolve, and Claude adapters mention
AGENTS.md. Stdlib only.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
ROOT_CARD = REPO / "AGENTS.md"
REQUIRED_CARDS = [
    REPO / "crates/dokk-domain/AGENTS.md",
    REPO / "crates/dokk-owui/AGENTS.md",
    REPO / "crates/dokk-core/AGENTS.md",
    REPO / "crates/dokk-cli/AGENTS.md",
    REPO / "crates/dokk-server/AGENTS.md",
    REPO / "crates/dokk-local/AGENTS.md",
    REPO / "apple/AGENTS.md",
    REPO / "web/AGENTS.md",
    REPO / "design/AGENTS.md",
]
LINK_RE = re.compile(r"\[[^\]]+\]\(([^)]+)\)")
STALE_PHRASES = (
    "never rebuild the server",
    "Next phase: owned",
    "thin client for everything the server owns",
)


def fail(errors: list[str], message: str) -> None:
    errors.append(message)


def check_links(path: Path, errors: list[str]) -> None:
    text = path.read_text(encoding="utf-8")
    for raw in LINK_RE.findall(text):
        target = raw.split("#", 1)[0].strip()
        if not target or target.startswith(("http://", "https://", "mailto:")):
            continue
        resolved = (path.parent / target).resolve()
        try:
            resolved.relative_to(REPO)
        except ValueError:
            fail(errors, f"{path.relative_to(REPO)}: link escapes repo: {target}")
            continue
        if not resolved.exists():
            fail(errors, f"{path.relative_to(REPO)}: missing link target {target}")


def main() -> int:
    errors: list[str] = []
    if not ROOT_CARD.is_file():
        fail(errors, "missing root AGENTS.md")
        print("\n".join(errors), file=sys.stderr)
        return 1

    root_text = ROOT_CARD.read_text(encoding="utf-8")
    for card in REQUIRED_CARDS:
        rel = card.relative_to(REPO).as_posix()
        if not card.is_file():
            fail(errors, f"missing {rel}")
        elif rel not in root_text:
            fail(errors, f"root AGENTS.md does not list {rel}")

    for path in [ROOT_CARD, *REQUIRED_CARDS, REPO / "CLAUDE.md", REPO / "README.md"]:
        if path.is_file():
            check_links(path, errors)
            text = path.read_text(encoding="utf-8")
            for phrase in STALE_PHRASES:
                if phrase in text:
                    fail(errors, f"{path.relative_to(REPO)}: stale phrase {phrase!r}")

    for pointer in (REPO / "CLAUDE.md", REPO / "README.md"):
        if pointer.is_file() and "AGENTS.md" not in pointer.read_text(encoding="utf-8"):
            fail(errors, f"{pointer.name} does not point at AGENTS.md")

    agents_dir = REPO / ".claude/agents"
    if agents_dir.is_dir():
        for path in sorted(agents_dir.glob("*.md")):
            if path.name == "Explore.md":
                continue
            if "AGENTS.md" not in path.read_text(encoding="utf-8"):
                fail(errors, f"{path.relative_to(REPO)} does not point at AGENTS.md")

    if errors:
        print("agents-check: FAIL", file=sys.stderr)
        for item in errors:
            print(f"  {item}", file=sys.stderr)
        return 1
    print(f"agents-check: OK — {1 + len(REQUIRED_CARDS)} card(s)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
