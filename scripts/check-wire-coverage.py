#!/usr/bin/env python3
"""TD-2 gate 2: R4 wire-test coverage — every implemented endpoint has a wire test.

Parses crates/dokk-client source for TransportRequest constructors (impl routes)
and MockTransport canned routes (test routes), then checks impl ⊆ tested per
(method, path). Contract slices are the reporting layer: contracted-but-not-
implemented endpoints are "pending" (mining may run ahead of lanes — R3), and
tested-but-not-contracted routes are contract-gap candidates.

stdlib only; mirrors gen-contract.py conventions. Heuristic parser tuned to the
uniform resource patterns (const paths, format! templates, TransportRequest::
{get,post,new}, canned{,_get,_raw,_stream}); a route it cannot resolve counts as
a wildcard segment, never as a silent pass.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
CLIENT_SRC = REPO_ROOT / "crates" / "dokk-client" / "src"
CLIENT_TESTS = REPO_ROOT / "crates" / "dokk-client" / "tests"
DOMAINS_DIR = REPO_ROOT / "docs" / "api" / "domains"

CONST_RE = re.compile(r'const\s+(\w+)\s*:\s*&str\s*=\s*"([^"]*)"')
FN_RE = re.compile(r"(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?fn\s+(\w+)\s*[(<]")
METHOD = r"(?:crate::transport::)?HttpMethod::(Get|Post|Put|Patch|Delete)"
CTOR_RE = re.compile(
    r"TransportRequest::(get|post)\(\s*([^,]+),"
    rf"|TransportRequest::new\(\s*{METHOD}\s*,\s*([^,]+),"
)
CANNED_RE = re.compile(
    rf"\.canned\(\s*{METHOD}\s*,\s*([^,]+),"
    r"|\.canned_get\(\s*([^,]+),"
    rf"|\.canned_raw\(\s*{METHOD}\s*,\s*([^,]+),"
    rf"|\.canned_stream\(\s*{METHOD}\s*,\s*([^,]+),"
)
LET_RE = re.compile(r"let\s+(?:mut\s+)?(\w+)\s*=\s*")
HTTP_METHODS = {"Get": "GET", "Post": "POST", "Put": "PUT", "Patch": "PATCH", "Delete": "DELETE"}
ROUTE_PREFIXES = ("/api/", "/auth/", "/health", "/ready")


def strip_comments_strings_keep(src: str) -> str:
    """Blank out // and /* */ comments (keep string literals — routes live there)."""
    out = []
    i, n = 0, len(src)
    while i < n:
        if src.startswith("//", i):
            j = src.find("\n", i)
            i = n if j < 0 else j
        elif src.startswith("/*", i):
            j = src.find("*/", i + 2)
            i = n if j < 0 else j + 2
        elif src[i] == '"':
            j = i + 1
            while j < n:
                if src[j] == "\\":
                    j += 2
                    continue
                if src[j] == '"':
                    break
                j += 1
            out.append(src[i:j + 1])
            i = j + 1
        else:
            out.append(src[i])
            i += 1
    return "".join(out)


def balanced(src: str, start: int, open_ch: str, close_ch: str) -> int:
    """Index just past the balanced close for the opener at start (string-aware)."""
    depth = 0
    i, n = start, len(src)
    while i < n:
        c = src[i]
        if c == '"':
            i += 1
            while i < n and src[i] != '"':
                i += 2 if src[i] == "\\" else 1
        elif c == open_ch:
            depth += 1
        elif c == close_ch:
            depth -= 1
            if depth == 0:
                return i + 1
        i += 1
    return n


def fn_bodies(code: str) -> list[tuple[str, str]]:
    out = []
    for m in FN_RE.finditer(code):
        brace = code.find("{", m.end())
        if brace < 0:
            continue
        end = balanced(code, brace, "{", "}")
        out.append((m.group(1), code[brace:end]))
    return out


def split_args(argsrc: str) -> list[str]:
    args, depth, cur, i, n = [], 0, [], 0, len(argsrc)
    while i < n:
        c = argsrc[i]
        if c == '"':
            j = i + 1
            while j < n and argsrc[j] != '"':
                j += 2 if argsrc[j] == "\\" else 1
            cur.append(argsrc[i:j + 1])
            i = j + 1
            continue
        if c in "([{":
            depth += 1
        elif c in ")]}":
            depth -= 1
        if c == "," and depth == 0:
            args.append("".join(cur).strip())
            cur = []
        else:
            cur.append(c)
        i += 1
    if cur:
        args.append("".join(cur).strip())
    return args


def resolve_route(expr: str, consts: dict[str, str], locals_: dict[str, str]) -> str | None:
    expr = expr.strip().lstrip("&")
    if expr.startswith('"') and expr.endswith('"'):
        return json.loads(expr)
    if expr.startswith("format!("):
        inner = expr[len("format!("):balanced(expr, len("format!(") - 1, "(", ")") - 1]
        args = split_args(inner)
        if not args or not args[0].startswith('"'):
            return None
        fmt = json.loads(args[0])
        vals = [resolve_route(a, consts, locals_) or "*" for a in args[1:]]
        out, vi = [], 0
        pos = 0
        for m in re.finditer(r"\{([^}]*)\}", fmt):
            out.append(fmt[pos:m.start()])
            name = m.group(1)
            if name:  # inline-capture interpolation: {CHAT_UUID}
                val = consts.get(name) or locals_.get(name)
                out.append(json.loads(val) if val and val.startswith('"') else (val or "*"))
            elif vi < len(vals):
                out.append(vals[vi])
                vi += 1
            else:
                out.append("*")
            pos = m.end()
        out.append(fmt[pos:])
        return "".join(out)
    if re.fullmatch(r"\w+", expr):
        if expr in locals_:
            return resolve_route(locals_[expr], consts, locals_)
        if expr in consts:
            return consts[expr]
    return None  # unresolvable → caller treats as wildcard route


def routes_in(body: str, consts: dict[str, str], ctor: re.Pattern) -> list[tuple[str, str]]:
    locals_: dict[str, str] = {}
    for m in LET_RE.finditer(body):
        rest = body[m.end():]
        if rest.startswith("format!("):
            end = balanced(rest, len("format!(") - 1, "(", ")")
            locals_[m.group(1)] = rest[:end]
        else:
            lit = re.match(r'"[^"]*"', rest)
            if lit:
                locals_[m.group(1)] = lit.group(0)
            elif re.match(r"\w+\s*;", rest):
                locals_[m.group(1)] = rest.split(";")[0].strip()
    pairs = []
    for m in ctor.finditer(body):
        groups = m.groups()
        if ctor is CTOR_RE:
            if groups[0]:  # ::get / ::post
                method, expr = groups[0].upper(), groups[1]
            else:  # ::new(HttpMethod::X, expr, ...)
                method, expr = HTTP_METHODS[groups[2]], groups[3]
        else:
            if groups[0]:
                method, expr = HTTP_METHODS[groups[0]], groups[1]
            elif groups[2]:
                method, expr = "GET", groups[2]
            elif groups[3]:
                method, expr = HTTP_METHODS[groups[3]], groups[4]
            else:
                method, expr = HTTP_METHODS[groups[5]], groups[6]
        route = resolve_route(expr, consts, locals_)
        if route is None:
            route = "*"  # dynamic route we cannot statically resolve
        route = route.split("?")[0]
        if route == "*" or route.startswith(ROUTE_PREFIXES):
            pairs.append((method, route))
    return pairs


def seg_match(a: str, b: str) -> bool:
    if a == b:
        return True
    wild = lambda s: s == "*" or (s.startswith("{") and s.endswith("}"))
    return wild(a) or wild(b)


def routes_match(a: str, b: str) -> bool:
    sa, sb = a.strip("/").split("/"), b.strip("/").split("/")
    if len(sa) != len(sb):
        return False
    if a.endswith("/") != b.endswith("/"):
        return False
    return all(seg_match(x, y) for x, y in zip(sa, sb))


def scan_file(path: Path, all_test: bool = False,
              consts_pool: dict[str, str] | None = None) -> tuple[list[tuple[str, str]], list[tuple[str, str]]]:
    src = strip_comments_strings_keep(path.read_text(encoding="utf-8"))
    consts = dict(CONST_RE.findall(src))
    if consts_pool:
        consts = {**consts_pool, **consts}  # per-file definitions win
    cut = src.find("#[cfg(test)]")
    if all_test:
        impl_src, test_src = "", src
    else:
        impl_src, test_src = (src, "") if cut < 0 else (src[:cut], src[cut:])
    impl = [p for _, body in fn_bodies(impl_src) for p in routes_in(body, consts, CTOR_RE)]
    tests = [p for _, body in fn_bodies(test_src) for p in routes_in(body, consts, CANNED_RE)]
    tests += [p for _, body in fn_bodies(test_src) for p in routes_in(body, consts, CTOR_RE)]
    return impl, tests


def contract_pairs(domain: str) -> list[tuple[str, str]]:
    p = DOMAINS_DIR / f"{domain}.json"
    if not p.is_file():
        return []
    data = json.loads(p.read_text(encoding="utf-8"))
    return [(m.upper(), path) for path, ops in (data.get("paths") or {}).items()
            for m in ops if m in ("get", "post", "put", "patch", "delete")]


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--domain", nargs="*", help="limit to these domains")
    args = ap.parse_args()

    impl_by_domain: dict[str, list[tuple[str, str]]] = {}
    tests_by_domain: dict[str, list[tuple[str, str]]] = {}
    test_pairs: list[tuple[str, str]] = []

    def domain_of(stem: str) -> str:
        return {"auth": "auths", "completions": "completions", "realtime_fixture": "realtime",
                "lib": "probes"}.get(stem, stem)

    global_consts: dict[str, str] = {}
    for f in sorted(CLIENT_SRC.rglob("*.rs")):
        if f.name != "mod.rs" and "/bin/" not in f.as_posix():
            global_consts.update(CONST_RE.findall(strip_comments_strings_keep(f.read_text(encoding="utf-8"))))
    for f in sorted(CLIENT_TESTS.glob("*.rs")):
        global_consts.update(CONST_RE.findall(strip_comments_strings_keep(f.read_text(encoding="utf-8"))))

    for f in sorted(CLIENT_SRC.rglob("*.rs")):
        if f.name == "mod.rs" or "/bin/" in f.as_posix():
            continue
        rel = f.relative_to(REPO_ROOT).as_posix()
        is_test_mod = (f.name == "tests.rs" or f.name.endswith("_tests.rs")
                       or f.name.startswith("test_") or "/tests/" in rel)
        impl, tests = scan_file(f, all_test=is_test_mod, consts_pool=global_consts)
        d = domain_of(f.stem)
        test_pairs.extend(tests)
        tests_by_domain.setdefault(d, []).extend(tests)
        if impl:
            impl_by_domain.setdefault(d, []).extend(impl)
    for f in sorted(CLIENT_TESTS.glob("*.rs")):
        _, tests = scan_file(f, all_test=True, consts_pool=global_consts)
        test_pairs.extend(tests)
        tests_by_domain.setdefault(domain_of(f.stem), []).extend(tests)

    failures = 0
    domains = sorted(set(impl_by_domain) | {p.stem for p in DOMAINS_DIR.glob("*.json")})
    if args.domain:
        domains = [d for d in domains if d in args.domain]
    print(f"{'domain':<14} {'contracted':>10} {'impl':>5} {'tested':>7} {'pending':>8}  uncovered-impl")
    for d in domains:
        impl = sorted(set(impl_by_domain.get(d, [])))
        contracted = sorted(set(contract_pairs(d)))
        if not impl and not contracted:
            continue
        uncovered = [(m, r) for m, r in impl
                     if not any(tm == m and routes_match(tr, r) for tm, tr in test_pairs)]
        covered_contract = [(m, r) for m, r in contracted
                            if any(tm == m and routes_match(tr, r) for tm, tr in test_pairs)]
        pending = [(m, r) for m, r in contracted if (m, r) not in covered_contract]
        gaps = sorted({(tm, tr) for tm, tr in tests_by_domain.get(d, [])
                       if tr.startswith(ROUTE_PREFIXES) and "*" not in tr
                       and not any(tm == m and routes_match(tr, r) for m, r in contracted)}) if contracted else []
        print(f"{d:<14} {len(contracted):>10} {len(impl):>5} {len(covered_contract):>7} {len(pending):>8}"
              f"  {uncovered if uncovered else '—'}")
        for m, r in gaps:
            print(f"  contract-gap candidate: {m} {r} (tested but not contracted)")
        failures += len(uncovered)
    if failures:
        print(f"check-wire-coverage: FAIL — {failures} implemented endpoint(s) without a wire test (R4)", file=sys.stderr)
        sys.exit(1)
    print("check-wire-coverage: OK — every implemented endpoint has a wire test")


if __name__ == "__main__":
    main()
