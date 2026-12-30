#!/usr/bin/env python3
"""Phase R domain scaffolder (phase-r-architecture.md R1.4).

Emits the R6 stub shape for a new domain across all five layers — client
resource + wire-test stub, FFI stub, CLI stub, SwiftUI stub — so future
domains arrive modular by construction. Never invents contract fields
(stubs model nothing; the slice is cited, not parsed into types), never
clobbers existing files, never edits frozen wiring: it prints the
integrator checklist instead. --check runs a tempdir self-test that also
proves the emitted stubs pass the new-file gates (density, atomicity,
length). stdlib only.

Usage:
  scaffold-domain.py <domain> --owner "<owning lane/phase>" [--slice PATH]
  scaffold-domain.py --check
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import re
import sys
import tempfile
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
DOMAIN_RE = re.compile(r"^[a-z][a-z0-9_]*$")
# `mod <domain>;` must be valid Rust — keywords cannot be module names.
RUST_KEYWORDS = {
    "as", "async", "await", "box", "break", "const", "continue", "crate", "dyn",
    "else", "enum", "extern", "false", "fn", "for", "if", "impl", "in", "let",
    "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self",
    "static", "struct", "super", "trait", "true", "type", "unsafe", "use",
    "where", "while", "yield",
}

RESOURCE = '''//! `{d}` domain — R6 stub until {owner}; no wire fields modeled (R3/R4).

use std::sync::Arc;

use crate::auth::AuthSource;
use crate::error::DokkClientError;
use crate::transport::Transport;

/// `{d}` domain client (stub).
#[derive(Clone)]
pub struct {res} {{
    transport: Arc<dyn Transport>,
    auth: AuthSource,
}}

impl {res} {{
    /// Bind the domain to a transport and credential.
    #[must_use]
    pub fn new(transport: Arc<dyn Transport>, auth: AuthSource) -> Self {{
        Self {{ transport, auth }}
    }}

    /// Placeholder until {owner} implements this domain.
    ///
    /// # Errors
    ///
    /// Always [`DokkClientError::NotImplemented`].
    #[allow(clippy::unused_async, clippy::unused_async_trait_impl)]
    pub async fn list(&self) -> Result<serde_json::Value, DokkClientError> {{
        let _ = (&self.transport, &self.auth);
        Err(DokkClientError::NotImplemented(
            "{d}: implemented by {owner}".into(),
        ))
    }}
}}
'''

WIRE_TEST = '''//! `{d}` wire-shape stub (R4/R6): the R6 hint must name its owner.
//! The owning lane replaces this with per-endpoint MockTransport tests.

use std::sync::Arc;

use dokk_client::resources::{res};
use dokk_client::{{AuthSource, MockTransport, DokkClientError}};

#[tokio::test]
async fn stub_names_owner() {{
    let resource = {res}::new(Arc::new(MockTransport::new()), AuthSource::Anonymous);
    let err = resource.list().await.unwrap_err();
    assert!(matches!(err, DokkClientError::NotImplemented(ref m) if m.contains("{owner}")));
}}
'''

FFI = '''use super::{{DokkController, DokkError}};

#[uniffi::export]
impl DokkController {{
    /// `{d}` placeholder ({owner}); records pre-declared in `_records.md` (R5).
    ///
    /// # Errors
    /// Always [`DokkError::Unimplemented`] naming the owning lane.
    #[allow(clippy::unused_self)]
    pub fn list_{d}(&self) -> Result<(), DokkError> {{
        Err(DokkError::Unimplemented {{
            hint: "{d}: implemented by {owner}".into(),
        }})
    }}
}}
'''

CLI = '''/// `dokk {kebab}` placeholder — R6 stub until {owner}.
///
/// # Errors
/// Always: not implemented yet; the error names the owner.
pub fn run() -> anyhow::Result<()> {{
    anyhow::bail!("{kebab} is not implemented yet — owned by {owner}")
}}

#[cfg(test)]
mod tests {{
    #[test]
    fn stub_names_owner() {{
        let msg = super::run().unwrap_err().to_string();
        assert!(msg.contains("{owner}"), "{{msg}}");
    }}
}}
'''

SWIFT = '''import SwiftUI

/// `{pascal}` feature placeholder (R6 stub until {owner}).
/// One public component per file; styling is tokens-only.
public struct {pascal}View: View {{
    public init() {{}}

    public var body: some View {{
        VStack(spacing: DokkTheme.Spacing.md) {{
            Text("{pascal}")
                .font(.dokkHeadline)
                .foregroundStyle(DokkTheme.Palette.text)
            Text("Not implemented yet — owned by {owner}.")
                .font(.dokkBody)
                .foregroundStyle(DokkTheme.Palette.textMuted)
        }}
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(DokkTheme.Palette.background)
        .accessibilityLabel("{pascal}: not implemented yet")
    }}
}}
'''


def pascal(d: str) -> str:
    return "".join(p.capitalize() for p in d.split("_"))


def targets(root: Path, d: str) -> tuple[dict[str, str], dict[str, str]]:
    res, pasc, kebab = pascal(d) + "Resource", pascal(d), d.replace("_", "-")
    fmt = {"d": d, "res": res, "pascal": pasc, "kebab": kebab}
    return {
        f"crates/dokk-client/src/resources/{d}.rs": RESOURCE,
        f"crates/dokk-client/tests/{d}_wire.rs": WIRE_TEST,
        f"crates/dokk-core/src/ffi/{d}.rs": FFI,
        f"crates/dokk-cli/src/cmd/{d}.rs": CLI,
        f"apple/Shared/Features/{pasc}/{pasc}View.swift": SWIFT,
    }, fmt


def generate(root: Path, d: str, owner: str, slice_path: Path | None) -> list[Path]:
    if not DOMAIN_RE.match(d) or d in RUST_KEYWORDS:
        sys.exit(f"scaffold-domain: invalid domain '{d}' (snake_case, not a Rust keyword)")
    if not owner or re.search(r'["\\\n{}]', owner):
        sys.exit("scaffold-domain: --owner must be non-empty without quotes/braces/newlines")
    files, fmt = targets(root, d)
    existing = [p for p in files if (root / p).exists()]
    if existing:
        sys.exit("scaffold-domain: refusing to clobber:\n  " + "\n  ".join(existing))
    if slice_path is not None and not slice_path.is_file():
        sys.exit(f"scaffold-domain: slice not found: {slice_path}")
    written = []
    for rel, template in files.items():
        p = root / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(template.format(**fmt, owner=owner), encoding="utf-8")
        written.append(p)
    return written


def checklist(d: str, slice_path: Path | None) -> str:
    res, pasc, kebab = pascal(d) + "Resource", pascal(d), d.replace("_", "-")
    lines = [
        "Integrator wiring (frozen files — R2; lane stops here):",
        f"  crates/dokk-client/src/resources/mod.rs:  mod {d};  +  pub use {d}::{res};",
        f"  crates/dokk-client/src/lib.rs:            pub fn {d}(&self) -> resources::{res} accessor",
        f"  crates/dokk-core/src/ffi/mod.rs:        mod {d};",
        f"  crates/dokk-cli/src/cmd/mod.rs:         pub mod {d};",
        f"  crates/dokk-cli/src/main.rs:            Command::{pasc} variant + Debug arm + dispatch",
        f"  stub_tests (resources/mod.rs, ffi/stub_tests.rs): assert '{d}' names its owner",
        f"  docs/agents/_records.md:                pre-declare Dokk{pasc} records before modeling (R5)",
        "  make contract:                          regenerate aggregate once the slice lands (R3)",
    ]
    if slice_path is None or not slice_path.is_file():
        lines.insert(0, f"R3 WARNING: docs/api/domains/{d}.json missing — mine the contract slice "
                        "before implementing (stubs model nothing).")
    else:
        paths = sorted(json.loads(slice_path.read_text(encoding="utf-8")).get("paths", {}))
        lines.insert(0, f"Contract slice: {slice_path} ({len(paths)} path(s)): " + ", ".join(paths))
    return "\n".join(lines)


def load_gate(name: str):
    spec = importlib.util.spec_from_file_location(name, REPO_ROOT / "scripts" / f"{name}.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def self_check() -> None:
    density = load_gate("check-comment-density")
    atomicity = load_gate("check-ui-atomicity")
    length = load_gate("check-file-length")
    checks = 0
    with tempfile.TemporaryDirectory(prefix="dokk-scaffold-") as tmp:
        root = Path(tmp)
        written = generate(root, "sample_dom", "Self-Test Lane", None)
        assert len(written) == 5, written
        rels = {p.relative_to(root).as_posix() for p in written}
        assert rels == set(targets(root, "sample_dom")[0]), rels
        checks += 1
        markers = {
            "crates/dokk-client/src/resources/sample_dom.rs": "DokkClientError::NotImplemented",
            "crates/dokk-client/tests/sample_dom_wire.rs": "#[tokio::test]",
            "crates/dokk-core/src/ffi/sample_dom.rs": "DokkError::Unimplemented",
            "crates/dokk-cli/src/cmd/sample_dom.rs": "anyhow::bail!",
            "apple/Shared/Features/SampleDom/SampleDomView.swift": ": View",
        }
        for rel, marker in markers.items():
            text = (root / rel).read_text(encoding="utf-8")
            assert marker in text, (rel, marker)
            assert "Self-Test Lane" in text, rel
            comm, code = density.density(root / rel)
            assert code and comm / (comm + code) <= density.NEW_FILE_MAX, (rel, comm, code)
            n, cap = len(text.splitlines()), length.CAPS[length.kind(rel, text)]
            assert n <= cap, (rel, n, cap)
            checks += 1
        swift = (root / "apple/Shared/Features/SampleDom/SampleDomView.swift").read_text()
        assert atomicity.components(swift) == {"SampleDomView"}
        checks += 1
        try:
            generate(root, "sample_dom", "Self-Test Lane", None)
            raise AssertionError("clobber not refused")
        except SystemExit:
            checks += 1
        for bad in ("Bad-Name", "1x", "type", ""):
            try:
                generate(root, bad, "X", None)
                raise AssertionError(f"bad domain accepted: {bad}")
            except SystemExit:
                checks += 1
        try:
            generate(root, "other_dom", 'bad"owner', None)
            raise AssertionError("bad owner accepted")
        except SystemExit:
            checks += 1
    assert "mod.rs" in checklist("sample_dom", None)
    checks += 1
    print(f"scaffold-domain: OK — self-test passed ({checks} checks; stubs pass new-file gates)")


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("domain", nargs="?", help="snake_case domain name (e.g. knowledge)")
    ap.add_argument("--owner", help="owning lane/phase named in every R6 hint")
    ap.add_argument("--slice", metavar="PATH", help="contract slice (default docs/api/domains/<d>.json)")
    ap.add_argument("--root", metavar="DIR", help="repo root override (self-test)")
    ap.add_argument("--check", action="store_true", help="tempdir self-test (make check gate)")
    args = ap.parse_args()
    if args.check:
        self_check()
        return
    if not args.domain or not args.owner:
        ap.error("domain and --owner are required (or use --check)")
    root = Path(args.root) if args.root else REPO_ROOT
    d = args.domain
    slice_path = Path(args.slice) if args.slice else root / "docs" / "api" / "domains" / f"{d}.json"
    written = generate(root, d, args.owner, slice_path if slice_path.is_file() or args.slice else None)
    for p in written:
        print(f"  created {p.relative_to(root)}")
    print(checklist(d, slice_path))


if __name__ == "__main__":
    main()
