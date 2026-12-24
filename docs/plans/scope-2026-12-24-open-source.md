# Scope amendment — 2026-12-24: open source, disposable data, Postgres/Supabase

Status: **approved by the operator 2026-12-24** (session directive). Amends
`docs/plans/scope-2026-12-23-full-stack.md`, which stays the base scope;
where the two conflict, this amendment wins. Legal record: `docs/legal.md`
(revised same day).

## Decisions (operator, 2026-12-24)

1. **Open source under MIT.** Dokk is no longer personal-use-only. The
   ≤50-user product constraint and the legal "gate if the product opens up"
   are removed. Clause-4 branding risk for copied OWUI material is
   operator-owned (enterprise license if ever triggered) — not an
   engineering gate.
2. **Copy what helps; rewrite the rest.** Copying OWUI material where it
   saves time is authorized, with notices per `docs/legal.md`. The server
   core is a Rust rewrite; `vendor/` stays unmodified and unshipped.
3. **The live OWUI instance is a disposable test run.** No backup, no dated
   DB copy, no migrate-from-live, no staging-on-live-copy. The owned server
   starts from a **fresh schema** (OWUI semantics as reference). Keep OWUI
   running only as behavioral reference + interim client backend until
   parity; decommission is a trivial stop, still operator-confirmed.
4. **Database: Postgres-compatible, Supabase-connectable, modular.**
   Postgres + pgvector is the primary store (replaces SQLite + Chroma from
   the base scope). The store sits behind a port (Phase R ports-and-adapters
   seams); any Postgres works — a local container, Supabase Cloud, Neon,
   RDS. Architecture details delegated to the integrator; modularity is the
   requirement.
5. **Contract is the floor, not a straitjacket.** The five OWUI contract
   rules remain the v1 baseline for the internal client↔owned-server API
   (and binding for the interim client↔OWUI API). Where efficiency or UX
   demands, the owned server deviates and fixes at the root (P1/P6);
   changes land as versioned per-domain slices with citations (vendor
   `x-source` for inherited behavior, owned-server source for new behavior).
   No invented fields — the discipline survives the evolution.
6. **Dokk-native naming; OWUI references removed going forward.** New
   components are named for Dokk: `dokk-server`, `dokk-web`, `dokk-macos`,
   `dokk-ios`, `dokk-android`, `dokk-linux`, `dokk-windows`, per-arch
   artifacts (arm64/x86_64). Existing OWUI-flavored identifiers rename in
   behavior-preserving lanes (TD-8). Vendor citations and OWUI-shaped wire
   paths stay — provenance and contract, not branding.
7. **One design system across web + native; native feel preserved.**
   Same tokens (color, type, spacing, radii, elevation, motion) from
   `design/tokens.json` for web/macOS/iOS; Android/Linux/Windows generators
   follow. A design spike (TD-9) defines schema, generators, component
   anatomy, and deterministic guardrails before web/UI lanes. Operator UX
   direction: **denser than OWUI**, no dead whitespace, purposeful empty
   states/placeholders, feature-rich surfaces. Shared values, not shared
   widgets — each platform renders natively.
8. **Feature ambitions beyond parity (OWUI is the floor).** Easy hosting
   (binary + Postgres or managed); **device pairing** — connect a Mac (and
   later other devices) to the server as a device node exposing shell,
   files, git, local Ollama (`dokk-local` capabilities, server-mediated per
   rule 3); **connector ecosystem** — model providers, MCP tool servers,
   knowledge connectors (oikb compat first); **prompt library** (save /
   share / version); as many MCP integrations as feasible. Sequenced in the
   coverage/feature waves after server + web parity; recorded here so no
   lane treats OWUI's feature set as the ceiling.

## What changes from the base scope

| Base scope (2026-12-23) | Amendment (2026-12-24) |
|---|---|
| Personal use, ≤50-user license gate | Open source, MIT; operator owns clause-4 risk |
| SQLite WAL v1; revisit Postgres later | Postgres + pgvector v1; Supabase connectable |
| Chroma files kept readable; sqlite-vec later | pgvector for embeddings/vectors |
| Dated DB copy first; staging on live-data copy | Fresh schema; no backup/migration ceremony |
| Copying allowed under personal-use directive | Copying allowed with notices; MIT project |
| Single household user | Multi-user from day one (open-source users) |
| OWUI-flavored naming (`dokk-owui`, `Owui*`) | Dokk-native names; removal tracked TD-8 |
| Tokens single-source (Swift + CSS) | One design system for all platforms; denser than OWUI, purposeful empty states (TD-9 spike) |
| OWUI feature set as parity target | Parity is the floor; device pairing, connectors, MCP ecosystem, prompt library (decision 8) |

Unchanged: owned Rust server runs the agentic loop (rule 3); oikb HTTP
compatibility required; MCP interop-first; open-terminal optional; Svelte 5
+ Vite web app with generated `tokens.css`; design tokens; deterministic
gates; agent packs / merge-train; native apps + Rust client core + CLI as
first-class clients; Tailscale serve `:8443` (no Funnel); adjacent services
untouched; systemd units in-repo; zero secrets in git.

## Self-host story (open-source ease)

- `dokk-server` binary + one Postgres container (docker-compose) = full stack.
- Managed option: point the same binary at Supabase Cloud / Neon / RDS —
  connection string only, no code change.
- Supabase services beyond Postgres (GoTrue / Storage / Realtime / Studio)
  are optional later adapters behind ports, not v1 machinery (P7). The
  server owns OWUI-shaped PKCE sessions, `sk-` REST keys, and socket.io
  realtime because the client contract requires them.

## Dokk-native naming targets

| Component | Name | Notes |
|---|---|---|
| Server | `dokk-server` | new crate; Postgres + pgvector behind a store port |
| Domain types | `dokk-domain` | deferred A3; extracted from the dokk-owui domain layer |
| Web app | `dokk-web` | Svelte 5 + Vite |
| macOS app | `dokk-macos` | bundle/target rename of DokkMac (TD-8 lane) |
| iOS app | `dokk-ios` | rename of DokkiOS (TD-8 lane) |
| Android / Linux / Windows | `dokk-android`, `dokk-linux`, `dokk-windows` | later native-everywhere lanes |
| Client core | `dokk-core` (UniFFI) stays; `dokk-owui` → Dokk-native rename (TD-8) | behavior-preserving |
| CLI | `dokk` binary stays | crate `dokk-cli` already native |
| Artifacts | per-arch suffixes `arm64` / `x86_64` | release matrix per platform |

## Design-system spike (before web/UI lanes)

Research + proposal; verdicts land in `docs/spikes/design-system-2026-12-24.md`
before implementation (determinism-spike precedent). Scope:

- **Inventory:** current `design/tokens.json` → `gen-tokens.py` →
  `DokkTheme.swift` + `tokens.css`; existing tokens-only and atomicity gates.
- **Take from (permissive, with notices):** OWUI theme values as behavioral
  reference; shadcn/ui + Radix semantic-token patterns (MIT); Material 3
  token layers (Apache-2.0); Apple HIG for native idioms; Tailwind scales
  (MIT); Inter / OFL fonts. W3C DTCG token format evaluated.
- **Decide:** primitive → semantic → component token layers; typography,
  spacing, radii, elevation, motion, **density** scales; per-platform
  generators (Swift, CSS now; Compose / XAML later) staying deterministic
  and stdlib-only; component anatomy specs shared across platforms (same
  states / structure, native rendering).
- **Guardrails (deterministic gates):** tokens-only styling greps per
  platform; generated-output drift check; contrast / a11y checks; P4
  extended with a density + purposeful-empty-state checklist; visual
  snapshots later.
- **UX direction (operator):** denser than OWUI, no dead whitespace, empty
  states that inform and offer actions, feature-rich rather than sparse.

## Execution order (updated)

0. Inventory — done (`docs/infra-inventory.md`)
1. Scope + legal — approved 2026-12-23, amended 2026-12-24
2. Phase R architecture refactor — complete (`docs/architecture.md`)
3. **Owned Rust server** — fresh Postgres schema, auth, completions loop,
   oikb surface (`dokk-server` / `dokk-domain`, native naming from commit
   one). Operator go required to start.
3b. **Design-system spike** (TD-9) — research + verdicts; runs alongside
   Step 3, must land before Step 5 and the next apple UI lane.
4. Staging on dev data → operator-approved cutover (test instance stops)
5. Web app parity (login, model picker, streaming chat) on the approved
   design system, then divergence
6. Fix-it backlog + coverage/feature waves (device pairing, connectors,
   MCP ecosystem, prompt library) via the scaffolder; TD-8 naming lanes
   scheduled alongside

Never skip: frozen-file approval, cutover confirmation, decommission
confirmation. (Scope merge is done; DB-copy approval is dropped.)
