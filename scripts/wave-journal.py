#!/usr/bin/env python3
"""Durable wave journal — restart-idempotent workflow stages (spike (b) fix).

Incident 2026-12-23: a session restart re-spawned already-APPROVE'd verify
stages because the harness workflow journal is session-scoped. This journal
lives in the git common dir (shared by ALL worktrees, survives session
restarts, never committed): <git-common-dir>/dokk-wave-journal/<wave>.json.

Workflow stages key results by content, so a restart skips finished work and
rework invalidates naturally:
  <lane>:impl            — lane implementation result (branch, commits, gates)
  <lane>:gates:<sha>     — deterministic gate bundle at branch head <sha>
  <lane>:verify:<sha>    — J6 wire verdict at <sha>
  <lane>:review:<sha>    — J7 review verdict at <sha>
A fix/rebase moves the branch head → new sha → old keys miss → re-verify.

Usage (agents call these via Bash; workflow scripts cannot touch fs):
  wave-journal.py put <wave> <key> (--json '<data>' | --file <path>)
  wave-journal.py get <wave> <key>          # prints JSON; exit 1 on miss
  wave-journal.py list <wave>               # compact key → verdict summary
  wave-journal.py invalidate <wave> <lane>  # drop all keys for a lane
"""

from __future__ import annotations

import argparse
import fcntl
import json
import os
import subprocess
import sys
import time
from pathlib import Path


def journal_dir() -> Path:
    common = subprocess.run(["git", "rev-parse", "--git-common-dir"],
                            capture_output=True, text=True, check=True).stdout.strip()
    p = Path(common)
    if not p.is_absolute():
        p = Path.cwd() / p
    d = p.resolve() / "dokk-wave-journal"
    d.mkdir(parents=True, exist_ok=True)
    return d


def load(path: Path) -> dict:
    if path.is_file():
        return json.loads(path.read_text(encoding="utf-8"))
    return {}


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("op", choices=["put", "get", "list", "invalidate"])
    ap.add_argument("wave")
    ap.add_argument("key", nargs="?")
    ap.add_argument("--json", dest="json_data")
    ap.add_argument("--file")
    args = ap.parse_args()

    if not args.wave.replace("-", "").replace("_", "").isalnum():
        sys.exit("wave-journal: wave name must be alphanumeric/-/_")
    path = journal_dir() / f"{args.wave}.json"
    lock = path.with_suffix(".lock")

    with open(lock, "w") as lf:
        fcntl.flock(lf, fcntl.LOCK_EX)
        data = load(path)
        if args.op == "put":
            if not args.key:
                sys.exit("wave-journal: put needs a key")
            raw = Path(args.file).read_text(encoding="utf-8") if args.file else args.json_data
            if raw is None:
                sys.exit("wave-journal: put needs --json or --file")
            payload = json.loads(raw)  # validate before storing
            data[args.key] = {"ts": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                              "data": payload}
            tmp = path.with_suffix(".tmp")
            tmp.write_text(json.dumps(data, indent=1, sort_keys=True) + "\n", encoding="utf-8")
            os.replace(tmp, path)
            print(f"wave-journal: recorded {args.key}")
        elif args.op == "get":
            entry = data.get(args.key or "")
            if entry is None:
                sys.exit(1)
            print(json.dumps(entry["data"]))
        elif args.op == "list":
            for k in sorted(data):
                d = data[k].get("data") or {}
                verdict = d.get("verdict") if isinstance(d, dict) else None
                head = (d.get("commits") or [None])[-1] if isinstance(d, dict) else None
                print(f"{k}\t{data[k]['ts']}\t{verdict or head or 'recorded'}")
        elif args.op == "invalidate":
            prefix = f"{args.key}:"
            dropped = [k for k in data if k == args.key or k.startswith(prefix)]
            for k in dropped:
                del data[k]
            tmp = path.with_suffix(".tmp")
            tmp.write_text(json.dumps(data, indent=1, sort_keys=True) + "\n", encoding="utf-8")
            os.replace(tmp, path)
            print(f"wave-journal: invalidated {len(dropped)} key(s) for {args.key}")


if __name__ == "__main__":
    main()
