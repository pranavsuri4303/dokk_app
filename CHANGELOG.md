# Changelog

All notable changes to Dokk. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versioning: [SemVer](https://semver.org/) (0.x during the full-client port;
1.0 at M4 exit). Single version source: `[workspace.package]` in `Cargo.toml`.

## [Unreleased]

### Fixed
- Overlapping CI runs no longer copy the warm Cargo cache when that copy would fill the runner disk
- CI deletes private per-run Cargo caches when a run finishes, removes orphaned copies and interrupted promote directories, keeps a 10 GiB / 10% free-space margin before copy or promote, caps each shared target cache at 15 GiB, and adds a scheduled disk-report and cache-cleanup job

### Changed
- Linux CI builds `dokk-server` after cheap gates, runs nextest in its own job, and starts smoke, migrations, and the restore drill from the uploaded binary while nextest runs
- Overlapping CI runs use a private Cargo target directory so they do not wait on one host-cache lock

## [0.4.1] - 2026-12-31

### Fixed
- Stable release deploys continue when the macOS build skips and publish succeeds

## [0.4.0] - 2026-12-31

### Added
- Path-classified GitHub Actions CI, lockfile cargo/npm/Playwright caches, and tag-driven release gates reused from `ci.yml`
- Runner probe that prefers the online self-hosted Linux machine, falls back to GitHub-hosted, and skips macOS jobs when no Mac runner is online
- README CI/Release/license badges and tailnet URLs for the running server
- Extra self-hosted Linux runner processes can run independent CI jobs together; shared CI databases stay serialized
- Stable tags can publish the static web bundle to `/srv/dokk/web/current` and record the tailnet UI URL

### Changed
- Public signup stays open after the first admin; new accounts default to role `user`
- Migration `0011` reopens a persisted `ui.enable_signup=false` left by the old bootstrap close
- Hosted CI Postgres generates a disposable password instead of a repository credential
- Self-hosted web CI installs Playwright without `--with-deps`, which needs sudo the runner user does not have
- Restore drill expects a second signup to succeed now that signup stays open after the first admin
- Playbook records branch, merge, clean-tree, tag, and Mac-boundary rules
- CI runs cheap gates before compile, reuses one `dokk-server` build, and stops repeating the server test suite in the migrations job
- CI starts one run per commit: pull requests cover branch CI, and `push` runs on `main` after merge
- Stable release tags deploy the web bundle and record the tailnet UI URL on the GitHub release

## [0.3.0] - 2026-12-31

### Added
- Design token contract freeze for the web wave: status, overlay, and code/diff roles plus settings layout metrics
- Wave 1 shared web UI: atoms and overlays, settings modal, ChatView model picker, and token-styled CodeViewer
- Named Dokk themes Forge, Plum, Harbor, Ink, and OLED alongside Graphite through Tide, with per-theme Inter, Vazirmatn, JetBrains Mono, and Montserrat stacks
- DSH chrome and T3-style model picker on the web and Apple galleries, including the design-system split
- Agent skills `dokk-code-architecture` and `dokk-comment-killer`

### Fixed
- Portable file list in `scripts/release/publish.sh` on macOS bash 3.2 (`mapfile` is unavailable)

### Changed
- Release publish job runs on the self-hosted `dokk` runner

### Security
- Release key management: release-only 1Password vault `Dokk-Release` + read-only `dokk-release` service account (90-day token stored in 1Password and repo secret `RELEASE_OP_SERVICE_ACCOUNT_TOKEN`); the Release workflow verifies the SSH signature of every tag against the 1Password-held release key before building; local `make release-publish` can read an optional fine-grained `GITHUB_RELEASE_TOKEN` from 1Password (CI keeps using the ephemeral `GITHUB_TOKEN`)

## [0.2.0] - 2026-12-31

### Added
- Rename `dokk-owui` → `dokk-client` (TD-8): `DokkClient`, `DokkClientError`, `DokkClientModel*`; skill `dokk-wire-check`; OWUI removed from user-facing architecture
- Explicit `AgentBackend` seam: native provider loop + ACP session behind one turn executor feeding the same event log and approvals
- Capability registry for model-facing tools (native + MCP sources) with `auto`/`ask`/`deny` approval policy at the execution boundary
- Session event-log HTTP read path: `GET /api/v1/sessions/{id}/events?after_seq=` (owner-checked cursor read)
- Contract → TypeScript client types: `scripts/gen-contract-types.py` + generated `web/src/lib/api/generated/contract.ts` + drift check in `make check`
- Server `workspace-files` domain (S13): read-only workspace list/stat/text/raw/search with path confinement and caps
- Session search `workspaces` scope now filters to sessions accounted to the caller's workspaces (`workspace_sessions`)
- Web Files inspector (U15–U18): lazy file tree, document preview (Markdown via `marked`+`dompurify`, paged text, images/PDF via blob URLs, CSV table), read-only code viewer (line numbers, wrap, copy, find, diff styling), clickable `path:line` file links in assistant/tool messages, desktop column + mobile sheet
- Apple A-FILES: `WorkspaceFilesResource` in `dokk-client` + MockTransport tests, flat `DokkWorkspaceFile*` UniFFI records + `DokkController` methods, SwiftUI `WorkspaceFilesView`/`FilePreviewView` + bridge/mock + chat toolbar sheet
- Server `workspace-changes` domain (S14): owner-checked read-only git changes list (branch/head/status/numstat) and per-file unified diff with path/ref confinement, caps and honest non-git handling
- Web Diff tab (U10) in the Files inspector: changed-file list with status/add/del counts, unified diff viewer, untracked toggle, error/empty states
- Sessions client + FFI: `SessionsResource::list_events` (wire tests) and flat `DokkSessionEvent`/`DokkSessionEventsPage` `list_session_events` replacing the R6 stub
- Tailnet deploy track (R3/R4-tailnet): `dokk-deploy` helper (checksum, backup, atomic swap, health + rollback), host provisioning script, secret bootstrap, backup systemd timer, `release.yml` `deploy-server` job for stable tags, ops docs
- ACP external-agent connector (stdio JSON-RPC, approval bridge, demo agent) + permission modes
- T3-inspired web sidebar, approval cards, tool-call rows, permission-mode selector
- Version tooling (`scripts/version.py`, `make version-check`) + tag-driven release workflow
- Live MCP client (stdio + streamable-HTTP), runtime status/reconnect, `mcp__<server>__<tool>` tools in the agent loop
- Hybrid session search: trigram lexical + pgvector semantic (`message_embeddings`, embedder backfill/progress)
- Compaction summarizer + token meter + shadow-history helper; aux-model catalog/effort validation + resolve
- Workspace session accounting (`workspace_sessions`) + `GET /workspaces/{id}/sessions`
- Reconciled the `groups`/`users` `UserInfoResponse` contract schema; `contract-types-check` now runs with `--strict-conflicts`
- Per-user, model-agnostic provider connections: encrypted API keys at rest (`connections.key_ciphertext`, AES-256-GCM via `DOKK_ENCRYPTION_KEY`, write-only with masked `key_hint`), model discovery `GET /api/v1/connections/{id}/models` (OpenAI-compatible `/models`, Ollama `/api/tags`), and per-user provider resolution at completion time (`meta.connection_id` / prefix / single-connection / env fallback)
- Web Settings → Providers: add any OpenAI-compatible or Ollama provider from presets (OpenAI, DeepSeek, Alibaba Model Studio, OpenRouter, Groq, Together, Fireworks, Mistral, xAI, Gemini, Moonshot, Ollama, LM Studio, custom), store keys encrypted per user, fetch models and add them to the picker; model-agnostic (Open WebUI-style) connections
- Auth sign-in UX: styled PKCE approval page with same-origin email/password sign-in + approve/deny, HTML escaping, secure cookie flags; Mac app email+password sign-in alongside PKCE browser login (dokk-client/core `sign_in`) + polished sign-in UI; `chat_id`/`title` in SSE frames for deterministic new-chat adoption, server default chat titles, Markdown replies, sidebar titles/timestamps, provider error states
- Local Mac release path: `make release` builds FFI → CLI/server/DokkMac.app/iOS sim/web, `make release-publish` uploads local artifacts to GitHub Releases; CI publish is idempotent against an existing release
- Release conventions + tag pipeline: single suite SemVer (one annotated `vX.Y.Z` tag, `-rc.N` prereleases never deployed), uniform artifact naming (`dokk-<component>-<version>-<os>-<arch>`), `make release-tag` enforcement helper; tag workflow publishes with least privilege (`contents: write` only on the publish job), merges local Mac + CI assets before regenerating `manifest.json`/`SHA256SUMS`, and serializes stable-tag production deploys
- Live tailnet cutover: owned `dokk-server` on rocket-server (`/opt/dokk/current` → release `72e3a98`) behind `tailscale serve :8443`, Open WebUI disabled, 1Password-seeded env, `dokk-deploy` service runner + narrow sudoers, `deployed-migration` = `0009`
- CI: PR #9 concurrency cancellation + docs-only job skipping + Postgres test fixes; deploy helper/backup use parsed `pg_dump` flags + `PGPASSWORD` (no URI in `PGDATABASE`)
- Per-domain API contract slices with vendor citations + `make contract` aggregator
- Release machinery: parallel platform builds, manifest + checksums (`make release`)
- CI: wasm32 readiness, Swift build/test, secret scan, branch policy, token grep
- Worker kit: invariants pack, per-crate AGENTS.md, coverage matrix, lane skills
- `socketio-next =0.2.1` pinned behind native-only `realtime` feature (MSRV 1.85)
- Chats/folders/pins clients: pagination, merge update, params/tags, pinned list
- Models detail endpoint (`GET /api/v1/models/model`) with access-grant types
- Socket.IO realtime: auth rotation, chat join/rejoin, envelope variants,
  sequence gap→resync; env-gated python-socketio fixture test
- App packaging: `make app` / `make ios-sim` → launchable DokkMac.app + iOS sim
  app over generated UniFFI bindings; `@Observable` migration
- Server ops: `scripts/db-backup.sh` / `db-restore.sh`, `make restore-drill` + CI job,
  `docs/ops-runbook.md`; migration expand/contract hard gate via `deployed-migration` marker
- Shared Rust core: `dokk-owui` (PKCE auth primitives, chats list/get with DAG
  flattening, models list, SSE completions), `dokk-core` UniFFI boundary,
  `dokk-cli` (`dokk` binary), `dokk-local` macOS tools scaffold
- SwiftUI macOS/iOS skeletons with single-source design tokens
- XCFramework packaging (`make ffi`)

### Fixed
- `dokk ask` new conversations use the vendor-native new-chat path
  (`parent_id: null`, no fabricated chat_id) — live-verified vs rocket-server
