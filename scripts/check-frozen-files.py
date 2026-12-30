#!/usr/bin/env python3
"""TD-2 gate 4: R2 frozen-file + R1 ownership detector for lane diffs.

Front-runs LLM review: a lane that touches integrator-only files or strays
outside its domain ownership fails here, deterministically, before a reviewer
spends tokens discovering it. Integrator runs with --integrator (merge train,
dep PRs, gate work legitimately touch shared files).

stdlib only. Usage:
  check-frozen-files.py --base main --domain chats folders pins
  check-frozen-files.py --base main --integrator
"""

from __future__ import annotations

import argparse
import fnmatch
import subprocess
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent

# R2 — integrator-only (docs/agents/_invariants.md).
FROZEN = [
    "**/lib.rs", "**/mod.rs", "**/main.rs", "**/Cargo.toml", "Cargo.lock",
    "**/Package.swift", "**/DokkBridge.swift", "design/tokens.json",
    "docs/api/openapi-subset.json", "Makefile", ".github/workflows/*", "scripts/**",
]

# R1 — per-domain ownership; extras are the documented exceptions.
def owned(domain: str) -> list[str]:
    d = domain.lower()
    pats = [
        f"crates/dokk-client/src/resources/{d}.rs",
        f"crates/dokk-client/src/resources/{d}/**",
        f"crates/dokk-core/src/ffi/{d}.rs",
        f"crates/dokk-core/src/ffi/{d}/**",
        f"crates/dokk-cli/src/cmd/{d}.rs",
        f"apple/shared/features/{d}/**",
        f"docs/api/domains/{d}.json",
        f"docs/agents/{d}.md",
        f"crates/dokk-client/tests/fixtures/{d}/**",
    ]
    extras = {
        "auths": ["crates/dokk-client/src/auth.rs"],
        "chats": ["crates/dokk-client/src/chats.rs"],
        "completions": ["crates/dokk-client/src/completions.rs"],
        "realtime": ["crates/dokk-client/src/socketio.rs", "crates/dokk-client/src/realtime.rs",
                     "crates/dokk-client/tests/realtime_fixture.rs"],
        # Whole-crate ownership until server sub-lanes (S3+) split it.
        "server": ["crates/dokk-server/**"],
    }
    return pats + extras.get(d, [])


def matches(path: str, pats: list[str]) -> bool:
    p = path.lower()
    pats = [pat.lower() for pat in pats]
    return any(fnmatch.fnmatch(p, pat) or fnmatch.fnmatch(p, pat.replace("/**", "/*"))
               or (pat.endswith("/**") and p.startswith(pat[:-3] + "/")) for pat in pats)


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--base", default="main", help="diff base (default main)")
    ap.add_argument("--head", default="HEAD", help="diff head (default HEAD)")
    ap.add_argument("--domain", nargs="*", default=[], help="lane's owned domain(s) for R1 check")
    ap.add_argument("--allow", nargs="*", default=[], help="lane-declared additional globs (pack/integrator-approved)")
    ap.add_argument("--integrator", action="store_true", help="shared-file edits are authorized")
    args = ap.parse_args()

    res = subprocess.run(["git", "diff", "--name-only", f"{args.base}...{args.head}"],
                         cwd=REPO_ROOT, capture_output=True, text=True, check=True)
    changed = [ln for ln in res.stdout.splitlines() if ln]
    if not changed:
        print("check-frozen-files: OK — empty diff")
        return

    frozen_hits = [p for p in changed if matches(p, FROZEN)]
    stray = []
    if args.domain and not args.integrator:
        allow = [pat for d in args.domain for pat in owned(d)] + args.allow
        stray = [p for p in changed if not matches(p, allow) and p not in frozen_hits]

    if args.integrator:
        print(f"check-frozen-files: OK (integrator) — {len(changed)} path(s), "
              f"{len(frozen_hits)} shared-file edit(s) authorized")
        return
    problems = [f"R2 frozen file touched: {p}" for p in frozen_hits]
    problems += [f"R1 outside lane ownership ({','.join(args.domain)}): {p}" for p in stray]
    if problems:
        for msg in problems:
            print(f"check-frozen-files: FAIL: {msg}", file=sys.stderr)
        print("check-frozen-files: STOP — message the integrator; never edit shared files (R2)", file=sys.stderr)
        sys.exit(1)
    print(f"check-frozen-files: OK — {len(changed)} path(s) within lane ownership")


if __name__ == "__main__":
    main()
