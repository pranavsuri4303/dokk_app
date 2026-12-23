# Scope decision — 2026-12-23: native-everywhere v1 (user directive)

Status: **superseded as current execution authority 2026-12-23** by
`docs/plans/scope-2026-12-23-full-stack.md`. Native-everywhere remains a
later platform goal. Original record follows.

Status at writing: binding scope authority from 2026-12-23. Supersedes the former
"Android and web are out of scope for v1" and "single-user self-hosted"
non-goals. The **full restructure** of CLAUDE.md / SPEC.md / the port plan
(v3) happens **after the Rust core seams land (Phase 0.7)**, per the user's
sequencing ("once the rust core is done … restrategise and structure core
claude documents better"). This record no longer governs current
execution; see `docs/plans/scope-2026-12-23-full-stack.md`.

## Decisions (user, 2026-12-23)

1. **Native-everywhere v1.** One release ships native apps for **macOS,
   Windows, Linux, iOS, Android**. Web remains a target via the WASM-ready
   core (the original directive named web; the app list omitted it —
   confirm at restructure).
2. **1Password architecture model.** Shared Rust core, **thin native UI per
   platform**, native device tools. Explicitly **not** a single cross-platform
   UI — the user chose native-everywhere for access to core device components.
   Reference: 1Password's Rust-core + thin-native-UI + native-tools approach.
3. **Feature floor = full OWUI parity**, including management/admin surfaces
   ("everything openwebui can in terms of management and stuff").
4. **Backend flexibility.** Start on the user's **Linux server**
   (OWUI / rocket-server). **Evaluate Supabase** (auth, storage, realtime,
   multi-user) as a complement or alternative — research spike, decision at
   restructure. Hosting on the Linux server for starters is explicitly fine.
5. **Multi-user.** Each user gets a space on the server.
6. **Server-mediated GitHub integration.** Create projects from repos, scan
   repos, build **memory + knowledge bases**; **prompt remotely from phone**.
   Repo-ingestion runs server-side (no client-side orchestration — rules 3/5).
7. **OSS inspiration.** Mine multiple open-source projects (not only OWUI)
   for features and introduce Dokk-native features (plan P1).

## What stays valid (no churn to in-flight work)

- Phase 0 / Phase 1 OWUI-client core is the foundation; R5 flat FFI, R7
  WASM cfg-gating, and the UniFFI boundary serve all platforms. UniFFI emits
  **Swift + Kotlin** from one definition (iOS/Android ride the existing
  boundary); Windows/Linux via C ABI or community bindgens (research in flight).
- `dokk-local`: `gix` and `portable-pty` are cross-platform; the macOS-only
  gating relaxes per platform lane in a future amendment (not now).
- No client-side orchestration: the repo-ingestion pipeline is a server
  component, not a client loop.

## Open questions for the restructure (research in flight)

- Web in v1? Windows/Linux UI toolkits (WinUI 3 / GTK4 / Qt); Android Compose;
  UniFFI bindgen coverage per platform (C#, C).
- Supabase vs OWUI for multi-user / admin parity; migration path.
- Repo-ingestion service home: OWUI functions/pipelines vs a Dokk server
  component; GitHub App vs OAuth; per-user space isolation.
- Which OSS projects to mine, and which features map to which seams.

Research outputs land in `/tmp/dokk-research/` (volatile scratch) and are
folded into tracked `docs/research/` + the v3 docs at restructure time, so
nothing the restructure depends on lives only in `/tmp`.
