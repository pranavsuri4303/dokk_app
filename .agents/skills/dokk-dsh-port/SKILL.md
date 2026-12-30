---
name: dokk-dsh-port
description: Port a DeepSeek Harness (DSH) concept or component into Dokk — DSH material formula, DSH-file to Dokk-target map, and the R6-stub-first rule. Use when porting a DSH-inspired server domain, FFI record, or UI surface.
---

# Port a DSH concept into Dokk

DeepSeek Harness (`dsh@0.4.0-rc.1`) is a design reference, never a runtime dependency.
Port the concept behind Dokk's own seams; never link or vendor DSH code.

## 1. Find and cite the DSH source

- Locate the concept in the installed DSH material and the research notes in
  `docs/plans/dsh-port-research-2026-12-28.md` (feature map §1.4, material formula §2.2).
- Every new contract field cites `x-source: dsh@0.4.0-rc.1 <path>:<lines>` (R3) — a
  recorded design observation validated by `scripts/check-citations.py`, not vendor
  immutability. Never invent fields (rule 4).

## 2. Map to the owning Dokk target

| DSH concept | Dokk target |
|---|---|
| Agent loop (turn → step → tool) | `crates/dokk-server/src/completions/` |
| MCP manager / transports | `crates/dokk-server/src/mcp/` |
| Workspace (project → environment → ordered dirs) | `crates/dokk-server/src/workspaces/` |
| Session search (FTS trigram + pgvector semantic) | `crates/dokk-server/src/search/` |
| Compaction (shadow replacement + summary route) | `crates/dokk-server/src/compaction/` |
| Auxiliary models (per-task model/effort routing) | `crates/dokk-server/src/aux-models/` |
| Git / forge (remotes, upstream, ahead-behind, worktree) | `crates/dokk-local/src/git/` |
| UI (components, chrome, settings cards) | `apple/Shared/` + `web/src/lib/components/` |

- Respect R1 ownership and R2 frozen files (`lib.rs`/`mod.rs`, `app.rs`, `main.rs`,
  `config.rs`, `Cargo.toml`, `Makefile`, `scripts/**`). Cross-domain needs escalate to
  the integrator.
- New capability is additive behind an existing seam (P3). New seam = integrator
  decision; STOP and escalate with options (P6-escalate).

## 3. Write the R6 stub first, then port

Land the stub before behaviour, then fill it in:

- Rust stubs return `Err(DokkError::Unimplemented { hint })` or
  `Err(DokkClientError::NotImplemented(...))` — **never** `todo!()` / `unimplemented!()`.
- Pre-declare every new flat FFI record in `docs/agents/_records.md` (R5) before it
  enters `crates/dokk-core/src/ffi/`.
- Flat only: unit-explicit names (`_unix_s` / `_unix_ms`), no `HashMap`/generics across
  the boundary, no wire types, no secrets (R9).
- Server loop rules: the loop, tools, RAG, approvals, and subagents are server-owned
  (R8, rules 3/5); clients never orchestrate. Completions keep the rule-3 quad.

## 4. DSH visual material formula

For any UI port, implement the DSH look with tokens only
(`design/tokens.json` → `make tokens`); never hardcode hex, radius, or type sizes.

- **Ink, not color.** Near-monochrome base `#fff` light / `#151517` dark, plus three
  lifted layer ramps (white in light; bluish-gray `rgb(35,35,36)` / `rgb(44,44,46)` /
  `rgb(53,54,56)` in dark).
- **One blue accent** for send, links, and focus only: `#4176E6` light / `#7AAAFF` dark.
  Primary buttons and switch tracks are monochrome ink.
- **0.5px hairlines** (DPR-aware `--dsh-hairline-width`) + low-alpha elevation shadows
  with the stroke baked in; elevated surfaces set `border: 0`.
- **`superellipse(1.5)` corners** globally; radius scale **4 / 8 / 12 / 16 / 20 / 28**;
  full-round shapes pair with `corner-shape: round`.
- **System-first type:** 14px/22 base, 13px rows, 11px captions, weights **≤500** in
  feature UI; SF Mono / JetBrains Mono for code; Montserrat only for brand.
- **Settings card:** R20, 0.5px stroke, `bg-layer-2` fill, 16px rows, 0.5px internal
  hairline dividers.
- Status uses semantic tokens, not borrowed roles; code/diff/terminal/selection have
  their own tokens. Web uses `corner-shape: superellipse(1.5)`; Apple uses a
  continuous-curvature corner abstraction where macOS 26 supports it.

## 5. Verify before handoff

| Packet | Fast gate |
|---|---|
| Rust server domain | `cargo test -p dokk-server` + flow integration tests; `make test-db` if Postgres changed; `scripts/server-smoke.sh` |
| Rust `dokk-local` | `cargo test -p dokk-local` |
| FFI | `make ffi` + `swift build --package-path apple` |
| SwiftUI | `swift build` + `swift test` + snapshot baseline |
| Svelte | `make web-check` (or `npm run check` + `npm run build`) + Playwright screenshot |
| Tokens | `make tokens` (idempotent) + `make tokens-check` + contrast/ui-token checks |
| Contract slice | `make contract-check` + `python3 scripts/check-citations.py --domains <domain>` |

Full bar before a checkpoint: `make check`, plus `make test-db` for server lanes.

## Never

- Runtime-link DSH, vendor its source, or copy its palette into components instead of tokens.
- Skip the R6 stub or write `todo!()`/`unimplemented!()`.
- Orchestrate tools/RAG/approvals client-side (R8).
- Invent contract fields or add a seam without integrator sign-off.
