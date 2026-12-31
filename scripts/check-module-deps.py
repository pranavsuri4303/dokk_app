#!/usr/bin/env python3
"""Phase R gate: module dependency direction (phase-r-architecture.md).

Hard crate rules: domain imports no sibling crate; client -> domain only;
cli -> client only (never core/uniffi); core -> client; local is an isolated
leaf; Swift never names client wire types (P2). Layer rules inside dokk-client:
domain/application
never import concrete infrastructure (reqwest, HttpTransport, socketio
engine, native net, mock). Today's mixed-file edges are baselined; NEW
violations fail. lib.rs/mod.rs/main.rs are composition-root wiring, exempt.
Unmapped files are permissive until the integrator maps them (lanes cannot
edit this frozen script). Inline #[cfg(test)] blocks, comments, and string
literals are stripped before scanning. stdlib import/path scan only.
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
BASELINE = REPO_ROOT / "scripts" / "module-deps-baseline.json"

# Crate-direction rules: (crate root, forbidden reference regex). Hard — no baseline.
CRATE_RULES = [
    ("crates/dokk-domain", r"\bdokk_(client|core|cli|local|server)\b"),
    ("crates/dokk-client", r"\bdokk_(core|cli|local)\b"),
    ("crates/dokk-cli", r"\bdokk_(core|local)\b|\buniffi\b"),
    ("crates/dokk-core", r"\bdokk_(cli|local)\b"),
    ("crates/dokk-local", r"\bdokk_(client|core|cli)\b"),
    ("crates/dokk-server", r"\bdokk_(client|core|cli|local)\b"),
]
# P2: client wire type names must never appear in Swift product code.
WIRE_NAMES = (r"\b(ChatDoc|ChatBody|RawMessage|ChatListEntry|CompletionRequest|ChatChunk|"
              r"ChatMessage|SessionTokens|AuthSource|DokkClientError|DokkClientModel|DokkClientModelDetail|"
              r"DokkClientModelUser|DokkClientAccessGrant|KnowledgeEntry|EventEnvelope|RealtimeEvent|"
              r"RealtimeTransport|TransportRequest|TransportResponse|MockTransport|"
              r"SocketIoRealtime|UnimplementedRealtime|flatten_thread|HttpMethod)\b")
SWIFT_GLOBS = ("apple/Shared/**/*.swift", "apple/DesignSystem/**/*.swift",
               "apple/Bridge/**/*.swift",
               "apple/macOS/**/*.swift", "apple/iOS/**/*.swift",
               "apple/GalleryMac/**/*.swift", "apple/GalleryiOS/**/*.swift")

# Layer map (integrator-maintained; extend at wiring time after each split).
LAYERS = {
    "crates/dokk-domain/src/chats.rs": "domain",
    "crates/dokk-domain/src/chats/tests.rs": "infrastructure",
    "crates/dokk-domain/src/error.rs": "domain",
    "crates/dokk-domain/src/realtime.rs": "domain",
    "crates/dokk-domain/src/realtime/envelope.rs": "domain",
    "crates/dokk-domain/src/realtime/events.rs": "domain",
    "crates/dokk-client/src/chats.rs": "domain",
    "crates/dokk-client/src/error.rs": "domain",
    "crates/dokk-client/src/realtime.rs": "domain",
    "crates/dokk-client/src/realtime/envelope.rs": "domain",
    "crates/dokk-client/src/realtime/events.rs": "domain",
    "crates/dokk-client/src/realtime/rt_trait.rs": "domain",
    "crates/dokk-client/src/realtime/tests.rs": "infrastructure",
    "crates/dokk-client/src/completions.rs": "application",
    "crates/dokk-client/src/completions/types.rs": "application",
    "crates/dokk-client/src/completions/sse_parser.rs": "application",
    "crates/dokk-client/src/completions/stream.rs": "application",
    "crates/dokk-client/src/completions/tests.rs": "infrastructure",
    "crates/dokk-client/src/client.rs": "application",
    "crates/dokk-client/src/client/accessors.rs": "application",
    "crates/dokk-client/src/auth.rs": "infrastructure",
    "crates/dokk-client/src/auth/endpoints.rs": "infrastructure",
    "crates/dokk-client/src/auth/loopback.rs": "infrastructure",
    "crates/dokk-client/src/auth/pkce.rs": "infrastructure",
    "crates/dokk-client/src/auth/refresh.rs": "infrastructure",
    "crates/dokk-client/src/auth/types.rs": "infrastructure",
    "crates/dokk-client/src/auth/tests.rs": "infrastructure",
    "crates/dokk-client/src/auth/tests/endpoints.rs": "infrastructure",
    "crates/dokk-client/src/auth/tests/loopback.rs": "infrastructure",
    "crates/dokk-client/src/auth/tests/misc.rs": "infrastructure",
    "crates/dokk-client/src/auth/tests/pkce.rs": "infrastructure",
    "crates/dokk-client/src/auth/tests/refresh.rs": "infrastructure",
    "crates/dokk-client/src/auth/tests/tokens.rs": "infrastructure",
    "crates/dokk-client/src/socketio.rs": "infrastructure",
    "crates/dokk-client/src/socketio/payloads.rs": "infrastructure",
    "crates/dokk-client/src/socketio/token_store.rs": "infrastructure",
    "crates/dokk-client/src/socketio/sequence.rs": "infrastructure",
    "crates/dokk-client/src/socketio/decode.rs": "infrastructure",
    "crates/dokk-client/src/socketio/native.rs": "infrastructure",
    "crates/dokk-client/src/socketio/client.rs": "infrastructure",
    "crates/dokk-client/src/socketio/tests.rs": "infrastructure",
    "crates/dokk-client/src/socketio/tests/payloads.rs": "infrastructure",
    "crates/dokk-client/src/socketio/tests/token_store.rs": "infrastructure",
    "crates/dokk-client/src/socketio/tests/sequence.rs": "infrastructure",
    "crates/dokk-client/src/socketio/tests/decode.rs": "infrastructure",
    "crates/dokk-client/src/socketio/tests/client.rs": "infrastructure",
    "crates/dokk-client/src/transport.rs": "infrastructure",
    "crates/dokk-client/src/transport/types.rs": "infrastructure",
    "crates/dokk-client/src/transport/trait_mod.rs": "infrastructure",
    "crates/dokk-client/src/transport/encoding.rs": "infrastructure",
    "crates/dokk-client/src/transport/http.rs": "infrastructure",
    "crates/dokk-client/src/transport/path.rs": "infrastructure",
    "crates/dokk-client/src/transport/tests.rs": "infrastructure",
    "crates/dokk-client/src/mock.rs": "infrastructure",
    "crates/dokk-client/src/mock/routing.rs": "infrastructure",
    "crates/dokk-client/src/mock/guard.rs": "infrastructure",
    "crates/dokk-client/src/mock/transport.rs": "infrastructure",
    "crates/dokk-client/src/mock/tests.rs": "infrastructure",
    "crates/dokk-client/src/resources/chats/types.rs": "application",
    "crates/dokk-client/src/resources/chats/tests.rs": "infrastructure",
    "crates/dokk-client/src/resources/chats/tests/part1.rs": "infrastructure",
    "crates/dokk-client/src/resources/chats/tests/part2.rs": "infrastructure",
    "crates/dokk-client/src/resources/folders/core.rs": "application",
    "crates/dokk-client/src/resources/folders/extra.rs": "application",
    "crates/dokk-client/src/resources/folders/types.rs": "application",
    "crates/dokk-client/src/resources/folders/tests.rs": "infrastructure",
    "crates/dokk-client/src/resources/folders/tests/part1.rs": "infrastructure",
    "crates/dokk-client/src/resources/folders/tests/part2.rs": "infrastructure",
    "crates/dokk-client/src/resources/models/client.rs": "application",
    "crates/dokk-client/src/resources/models/types.rs": "application",
    "crates/dokk-client/src/resources/models/tests.rs": "infrastructure",
    # ── dokk-server (S2 scaffold) ─────────────────────────────────────
    "crates/dokk-server/src/config.rs": "application",
    "crates/dokk-server/src/app.rs": "application",
    "crates/dokk-server/src/store/mod.rs": "application",
    "crates/dokk-server/src/store/users.rs": "application",
    "crates/dokk-server/src/store/credentials.rs": "application",
    "crates/dokk-server/src/store/sessions.rs": "application",
    "crates/dokk-server/src/store/api_keys.rs": "application",
    "crates/dokk-server/src/store/chats.rs": "application",
    "crates/dokk-server/src/store/models.rs": "application",
    "crates/dokk-server/src/error.rs": "application",
    "crates/dokk-server/src/infra/mod.rs": "infrastructure",
    "crates/dokk-server/src/infra/auth.rs": "infrastructure",
    "crates/dokk-server/src/infra/db_tests.rs": "infrastructure",
    "crates/dokk-server/src/infra/auth_mocks.rs": "infrastructure",
    "crates/dokk-server/src/infra/auth_rows.rs": "infrastructure",
    "crates/dokk-server/src/infra/auth_tests.rs": "infrastructure",
    "crates/dokk-server/src/infra/mocks.rs": "infrastructure",
    "crates/dokk-server/src/infra/chats_pg.rs": "infrastructure",
    "crates/dokk-server/src/infra/chats_rows.rs": "infrastructure",
    "crates/dokk-server/src/infra/chats_mocks.rs": "infrastructure",
    "crates/dokk-server/src/infra/models_pg.rs": "infrastructure",
    "crates/dokk-server/src/infra/models_mocks.rs": "infrastructure",
    # ── dokk-server auth (S3) ──────────────────────────────────────────
    "crates/dokk-server/src/auth/mod.rs": "application",
    "crates/dokk-server/src/auth/passwords.rs": "application",
    "crates/dokk-server/src/auth/tokens.rs": "application",
    "crates/dokk-server/src/auth/sessions.rs": "application",
    "crates/dokk-server/src/auth/sessions_types.rs": "application",
    "crates/dokk-server/src/auth/keys.rs": "application",
    "crates/dokk-server/src/auth/account.rs": "application",
    "crates/dokk-server/src/auth/middleware.rs": "application",
    "crates/dokk-server/src/auth/flow_tests.rs": "infrastructure",
    "crates/dokk-server/src/auth/flow_tests_account.rs": "infrastructure",
    "crates/dokk-server/src/infra/users_pg.rs": "infrastructure",
    # ── dokk-server chats (Wave B) ──────────────────────────────────────
    "crates/dokk-server/src/chats/mod.rs": "application",
    "crates/dokk-server/src/chats/routes.rs": "application",
    "crates/dokk-server/src/chats/routes_extras.rs": "application",
    "crates/dokk-server/src/chats/types.rs": "application",
    "crates/dokk-server/src/chats/flow_tests.rs": "infrastructure",
    # ── dokk-server models (Wave B) ─────────────────────────────────────
    "crates/dokk-server/src/models/mod.rs": "application",
    "crates/dokk-server/src/models/routes.rs": "application",
    "crates/dokk-server/src/models/types.rs": "application",
    "crates/dokk-server/src/models/flow_tests.rs": "infrastructure",
    # ── dokk-server folders + pins (S4 Wave B) ──────────────────────────
    "crates/dokk-server/src/store/folders.rs": "application",
    "crates/dokk-server/src/store/pins.rs": "application",
    "crates/dokk-server/src/folders/mod.rs": "application",
    "crates/dokk-server/src/folders/routes.rs": "application",
    "crates/dokk-server/src/folders/extra.rs": "application",
    "crates/dokk-server/src/folders/types.rs": "application",
    "crates/dokk-server/src/pins/mod.rs": "application",
    "crates/dokk-server/src/pins/routes.rs": "application",
    "crates/dokk-server/src/pins/types.rs": "application",
    "crates/dokk-server/src/infra/folders_pg.rs": "infrastructure",
    "crates/dokk-server/src/infra/folders_mocks.rs": "infrastructure",
    "crates/dokk-server/src/infra/pins_pg.rs": "infrastructure",
    "crates/dokk-server/src/infra/pins_mocks.rs": "infrastructure",
    "crates/dokk-server/src/folders/flow_tests.rs": "infrastructure",
    "crates/dokk-server/src/pins/flow_tests.rs": "infrastructure",
    # ── dokk-server completions (Wave B) ────────────────────────────────────
    "crates/dokk-server/src/completions/mod.rs": "application",
    "crates/dokk-server/src/completions/routes.rs": "application",
    "crates/dokk-server/src/completions/sse.rs": "application",
    "crates/dokk-server/src/completions/providers/mod.rs": "application",
    "crates/dokk-server/src/completions/providers/types.rs": "application",
    "crates/dokk-server/src/completions/providers/openai.rs": "infrastructure",
    "crates/dokk-server/src/completions/providers/ollama.rs": "infrastructure",
}
FORBIDDEN = {
    "reqwest": r"\breqwest\b",
    "http-transport": r"\bHttpTransport\b",
    "socketio-engine": r"\bcrate::socketio\b|\bsocketio_next\b",
    "native-net": r"\btokio::net\b|\bstd::net\b",
    "auth-module": r"\bcrate::auth\b",
    "mock-module": r"\bcrate::mock\b",
}
LAYER_FORBIDDEN = {
    "domain": ["reqwest", "http-transport", "socketio-engine", "native-net",
               "auth-module", "mock-module"],
    "application": ["reqwest", "http-transport", "socketio-engine", "native-net",
                    "mock-module"],
    "infrastructure": [],
}
WIRING_NAMES = {"lib.rs", "mod.rs", "main.rs"}


def clean_rust(text: str) -> str:
    """Blank out comments and string/char literal contents (structure kept)."""
    out: list[str] = []
    i, n = 0, len(text)
    while i < n:
        c = text[i]
        if text.startswith("//", i):
            j = text.find("\n", i)
            j = n if j < 0 else j
            out.append(" " * (j - i))
            i = j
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
            out.append("".join(ch if ch == "\n" else " " for ch in text[i:j]))
            i = j
        elif c == "r" and re.match(r'r#*"', text[i:]):
            m = re.match(r'r(#*)"', text[i:])
            hashes, j = m.group(1), i + m.end()
            end = text.find('"' + hashes, j)
            end = n if end < 0 else end + 1 + len(hashes)
            out.append("".join(ch if ch == "\n" else " " for ch in text[i:end]))
            i = end
        elif c == '"':
            j = i + 1
            while j < n and text[j] != '"':
                j += 2 if text[j] == "\\" else 1
            j = min(j + 1, n)
            out.append("".join(ch if ch == "\n" else " " for ch in text[i:j]))
            i = j
        elif c == "'" and re.match(r"'(\\.|[^'\\])'", text[i:]):
            m = re.match(r"'(\\.|[^'\\])'", text[i:])
            out.append(" " * m.end())
            i += m.end()
        else:
            out.append(c)
            i += 1
    return "".join(out)


def strip_cfg_test(text: str) -> str:
    """Remove #[cfg(test)] items (mod/fn/impl/use) from cleaned Rust text."""
    out: list[str] = []
    i, n = 0, len(text)
    while i < n:
        j = text.find("#[cfg(test)]", i)
        if j < 0:
            out.append(text[i:])
            break
        out.append(text[i:j])
        k = j + len("#[cfg(test)]")
        # Scan to the item terminator at paren/bracket depth 0: ';' ends a
        # declaration; '{' starts a body we skip with balanced braces.
        depth_paren = depth_bracket = 0
        while k < n:
            ch = text[k]
            if ch in "([":
                depth_paren += ch == "("
                depth_bracket += ch == "["
            elif ch in ")]":
                depth_paren -= ch == ")"
                depth_bracket -= ch == "]"
            elif depth_paren == 0 and depth_bracket == 0:
                if ch == ";":
                    k += 1
                    break
                if ch == "{":
                    depth = 1
                    k += 1
                    while k < n and depth:
                        depth += (text[k] == "{") - (text[k] == "}")
                        k += 1
                    break
            k += 1
        out.append("".join(ch if ch == "\n" else " " for ch in text[j:k]))
        i = k
    return "".join(out)


def rust_prod(text: str) -> str:
    return strip_cfg_test(clean_rust(text))


def layer_for(rel: str) -> str | None:
    if rel in LAYERS:
        return LAYERS[rel]
    p = Path(rel)
    if p.parent.as_posix() == "crates/dokk-client/src/resources" and p.name != "mod.rs":
        return "application"
    return None


def is_wiring(rel: str) -> bool:
    return Path(rel).name in WIRING_NAMES or "/bin/" in rel


def scan() -> tuple[dict[str, list[str]], list[str], int]:
    """(layer violations per file, hard violations, unmapped client file count)."""
    violations: dict[str, list[str]] = {}
    hard: list[str] = []
    unmapped = 0
    for crate, pat in CRATE_RULES:
        for f in sorted(REPO_ROOT.glob(f"{crate}/src/**/*.rs")) + sorted(REPO_ROOT.glob(f"{crate}/tests/**/*.rs")):
            rel = f.relative_to(REPO_ROOT).as_posix()
            code = rust_prod(f.read_text(encoding="utf-8", errors="replace"))
            if re.search(pat, code):
                hard.append(f"{rel}: forbidden crate reference ({pat})")
    for f in sorted(REPO_ROOT.glob("crates/dokk-client/src/**/*.rs")):
        rel = f.relative_to(REPO_ROOT).as_posix()
        if is_wiring(rel):
            continue
        layer = layer_for(rel)
        if layer is None:
            unmapped += 1
            continue
        code = rust_prod(f.read_text(encoding="utf-8", errors="replace"))
        hits = [vid for vid in LAYER_FORBIDDEN[layer] if re.search(FORBIDDEN[vid], code)]
        if hits:
            violations[rel] = sorted(hits)
    for pat in SWIFT_GLOBS:
        for f in sorted(REPO_ROOT.glob(pat)):
            rel = f.relative_to(REPO_ROOT).as_posix()
            if "/Bindings/" in rel or "/.build/" in rel or "/Binaries/" in rel or rel.endswith("Theme/DokkTheme.swift"):
                continue
            text = f.read_text(encoding="utf-8", errors="replace")
            text = re.sub(r"/\*.*?\*/", "", text, flags=re.S)
            text = re.sub(r"//[^\n]*", "", text)
            if re.search(WIRE_NAMES, text):
                hard.append(f"{rel}: client wire type name in Swift (P2)")
    return violations, hard, unmapped


def changed_files(base: str) -> set[str]:
    res = subprocess.run(["git", "diff", "--name-only", f"{base}...HEAD"],
                         cwd=REPO_ROOT, capture_output=True, text=True, check=True)
    return {ln for ln in res.stdout.splitlines() if ln}


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--update-baseline", action="store_true",
                    help="re-record mixed-file edges (integrator, after splits)")
    ap.add_argument("--diff", metavar="BASE", help="check only files changed vs BASE (lane gate)")
    ap.add_argument("--report", action="store_true", help="list baselined mixed-layer edges")
    args = ap.parse_args()

    violations, hard, unmapped = scan()
    if args.update_baseline:
        BASELINE.write_text(json.dumps(violations, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        print(f"check-module-deps: baseline updated ({len(violations)} file(s) with mixed-layer edges)")
        return
    if args.report:
        for rel, vids in sorted(violations.items()):
            print(f"  {rel}: {', '.join(vids)}")
        return

    baseline: dict[str, list[str]] = {}
    if BASELINE.is_file():
        baseline = json.loads(BASELINE.read_text(encoding="utf-8"))
    scope = changed_files(args.diff) if args.diff else None
    problems = list(hard)
    for rel, vids in sorted(violations.items()):
        if scope is not None and rel not in scope:
            continue
        known = set(baseline.get(rel, []))
        for vid in vids:
            if vid not in known:
                problems.append(f"{rel}: new {vid} import — inner layers never import outer (Phase R)")
    if problems:
        for msg in problems:
            print(f"check-module-deps: FAIL: {msg}", file=sys.stderr)
        sys.exit(1)
    edges = sum(len(v) for v in violations.values())
    print(f"check-module-deps: OK — {edges} baselined edge(s), {unmapped} unmapped (permissive)")


if __name__ == "__main__":
    main()
