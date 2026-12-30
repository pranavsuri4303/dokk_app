#!/usr/bin/env python3
"""Realtime contract checks as a script (retro 2026-12-23: the realtime J7 was
completed as integrator grep-checks — this encodes them, P7).

Covers docs/agents/_playbook.md rules 2/3 for the realtime path: no browser markers, no API
key on socket.io, CONNECT auth / user-join rotation / events:chat join shapes,
sequence gap→resync machinery, redacted Debug, and session_id = caller-supplied
sid (never fabricated). Judgment beyond these greps stays with /lane-review.

stdlib only. Exit 1 on any FAIL; prints a compact PASS/FAIL table with evidence.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
SOCKETIO = REPO_ROOT / "crates" / "dokk-client" / "src" / "socketio.rs"
COMPLETIONS = REPO_ROOT / "crates" / "dokk-client" / "src" / "completions.rs"
FFI_COMPLETIONS = REPO_ROOT / "crates" / "dokk-core" / "src" / "ffi" / "completions.rs"


def code_lines(path: Path) -> list[tuple[int, str]]:
    """Non-comment lines only (checks must not fire on doc prose)."""
    out = []
    in_block = False
    for i, ln in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        s = ln.strip()
        if in_block:
            if "*/" in s:
                in_block = False
            continue
        if s.startswith("/*"):
            if "*/" not in s:
                in_block = True
            continue
        if s.startswith("//"):
            continue
        out.append((i, ln))
    return out


def module_lines(root: Path) -> list[tuple[int, str]]:
    """Parent file + child-directory modules (Phase R splits keep the parent
    as mod/pub-use root; rule-2/3 patterns live in children). Scanning the
    whole module also catches violations hidden in a child."""
    files = [root] if root.is_file() else []
    child_dir = root.with_suffix("")
    if child_dir.is_dir():
        files += sorted(child_dir.rglob("*.rs"))
    out: list[tuple[int, str]] = []
    for f in files:
        out += code_lines(f)
    return out


def main() -> None:
    results: list[tuple[str, bool, str]] = []

    def check(name: str, ok: bool, evidence: str) -> None:
        results.append((name, ok, evidence))

    sock = module_lines(SOCKETIO)
    comp = module_lines(COMPLETIONS)
    ffi = code_lines(FFI_COMPLETIONS)

    markers = [(i, ln.strip()) for i, ln in sock
               if re.search(r"\b(Origin|Referer|Sec-Fetch|Sec-WebSocket-Extensions|User-Agent)\b", ln)
               and re.search(r"header|insert|append", ln, re.I)]
    check("no browser-marker headers set", not markers,
          f"socketio.rs:{markers[0][0]}" if markers else "socketio.rs — plain websocket upgrade")

    apikey = [(i, ln.strip()) for i, ln in sock if re.search(r"api_key|sk-[A-Za-z0-9]", ln)]
    check("no API key on socket.io (rule 2)", not apikey,
          f"socketio.rs:{apikey[0][0]}" if apikey else "socketio.rs — session token only")

    check("CONNECT auth {\"token\":…}", any('json!({ "token": token })' in ln for _, ln in sock),
          "socketio.rs connect_auth")
    check("user-join rotation {\"auth\":{\"token\":…}}",
          any('json!({ "auth": { "token": token } })' in ln for _, ln in sock), "socketio.rs rotation payload")
    check("events:chat join/leave payloads", any("events:chat" in ln for _, ln in sock),
          "socketio.rs events:chat")
    check("sequence gap→Resync machinery",
          any("Resync" in ln for _, ln in sock) and any(re.search(r"\b(gap|Gap)\b", ln) for _, ln in sock),
          "socketio.rs SeqObservation")
    check("Debug redacts token", any("<redacted>" in ln for _, ln in sock), "socketio.rs Debug impl")

    fab = [(i, ln.strip()) for i, ln in comp + ffi
           if "session_id" in ln and "new_v4" in ln and not ln.strip().startswith("assert")]
    check("session_id never fabricated (rule 3)", not fab,
          f"{fab[0][1][:60]}" if fab else "completions.rs + ffi/completions.rs — caller-supplied Option<sid>")
    check("session_id is Option (omitted when no socket)",
          any(re.search(r"pub session_id: Option<String>", ln) for _, ln in comp), "completions.rs session_id field")
    check("stream:true enforced", any(re.search(r"stream.*true|true.*stream", ln) for _, ln in comp),
          "completions.rs serialization")
    check("new-chat vendor path (parent_id:null)",
          any("agentic_new_chat" in ln for _, ln in comp) and any("parent_id" in ln for _, ln in comp),
          "completions.rs agentic_new_chat")

    width = max(len(n) for n, _, _ in results)
    failed = 0
    for name, ok, ev in results:
        print(f"{'PASS' if ok else 'FAIL'}  {name:<{width}}  {ev}")
        failed += not ok
    if failed:
        print(f"check-realtime: {failed} FAIL(s)", file=sys.stderr)
        sys.exit(1)
    print("check-realtime: OK")


if __name__ == "__main__":
    main()
