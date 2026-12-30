#!/usr/bin/env python3
"""Fail when agent instruction files drift from the tree.

Checks that root AGENTS.md exists, every nested card it lists exists, every
workspace crate/app has a card, the canonical playbook/invariants/README exist
and resolve their links, README points at AGENTS.md, no harness-specific
instruction files are present (CLAUDE.md, .claude/, .cursorrules,
copilot-instructions.md, ...), and skills live under .agents/skills/. Stdlib only.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
ROOT_CARD = REPO / "AGENTS.md"
REQUIRED_CARDS = [
    REPO / "crates/dokk-domain/AGENTS.md",
    REPO / "crates/dokk-client/AGENTS.md",
    REPO / "crates/dokk-core/AGENTS.md",
    REPO / "crates/dokk-cli/AGENTS.md",
    REPO / "crates/dokk-server/AGENTS.md",
    REPO / "crates/dokk-local/AGENTS.md",
    REPO / "apple/AGENTS.md",
    REPO / "web/AGENTS.md",
    REPO / "design/AGENTS.md",
    REPO / "docs/agents/agent.md",
    REPO / "docs/agents/sessions.md",
    REPO / "docs/agents/approvals.md",
    REPO / "docs/agents/mcp.md",
    REPO / "docs/agents/workspaces.md",
    REPO / "docs/agents/workspace-files.md",
    REPO / "docs/agents/workspace-changes.md",
    REPO / "docs/agents/providers.md",
    REPO / "docs/agents/search.md",
    REPO / "docs/agents/compaction.md",
    REPO / "docs/agents/aux-models.md",
    REPO / "docs/agents/forge.md",
]
CANONICAL_DOCS = [
    REPO / "docs/agents/_playbook.md",
    REPO / "docs/agents/_invariants.md",
    REPO / "README.md",
]
# Harness-specific instruction files are forbidden: AGENTS.md + nested cards +
# .agents/skills/ are the single instruction source. A harness that needs a
# pointer may use a one-line import resolving to AGENTS.md only by integrator
# exception.
BANNED_FILES = (
    "CLAUDE.md",
    "CLAUDE.local.md",
    ".cursorrules",
    ".windsurfrules",
    "GEMINI.md",
    ".aider.conf.yml",
    ".aiderignore",
    ".github/copilot-instructions.md",
)
BANNED_DIRS = (".claude/", ".cursor/", ".windsurf/", ".aider/")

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

    for path in [ROOT_CARD, *REQUIRED_CARDS, *CANONICAL_DOCS]:
        if path.is_file():
            check_links(path, errors)
            text = path.read_text(encoding="utf-8")
            for phrase in STALE_PHRASES:
                if phrase in text:
                    fail(errors, f"{path.relative_to(REPO)}: stale phrase {phrase!r}")

    if (REPO / "README.md").is_file() and "AGENTS.md" not in (REPO / "README.md").read_text(encoding="utf-8"):
        fail(errors, "README.md does not point at AGENTS.md")

    # Single instruction source: no harness-specific files or dirs on disk.
    for name in BANNED_FILES:
        if (REPO / name).exists():
            fail(errors, f"harness-specific instruction file present: {name}")
    for d in BANNED_DIRS:
        if (REPO / d).is_dir():
            fail(errors, f"harness-specific agent dir present: {d}")

    if not (REPO / ".agents" / "skills").is_dir():
        fail(errors, "missing .agents/skills/")

    if errors:
        print("agents-check: FAIL", file=sys.stderr)
        for item in errors:
            print(f"  {item}", file=sys.stderr)
        return 1
    print(f"agents-check: OK — {1 + len(REQUIRED_CARDS)} card(s), harness-agnostic")
    return 0


if __name__ == "__main__":
    sys.exit(main())
