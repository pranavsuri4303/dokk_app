# Stability machinery — CI/CD, versioned migrations, never-breaking changes

Status: **in execution.** Date 2026-12-25. Progress log at the bottom is
authoritative where it disagrees with the morning "Current state" tables.
Owner: operator (approval + D1–D6), integrator (execution).
Binding: `CLAUDE.md` merge bar, P7 minimal machinery (ratchets/scripts,
no new speculative seams), wave-level checkpoints.

GitHub Actions on 2026-12-25 evening cannot start jobs: account payments
failed or the spending limit needs an increase. Local gates are the merge
bar until billing is restored.

Goals:
1. **Never ship a breaking change by accident** — additive-only wire/DB evolution,
   deterministic diff gates against the last release (contract, schema, FFI surface).
2. **Versioned migrations with a proven upgrade path** — forward-only, checksummed,
   schema-snapshot-gated, expand/contract after first deployment.
3. **CI/CD complete** — merge protection, supply chain, coverage ratchet, apple test
   surface (TD-11/12/13), ops runbook.

## Current state (morning snapshot 2026-12-25 — superseded by the progress log)

### Gates in `make check` (21 targets on Mac = 20 `check-linux` gates + swift-lint)

| Gate | Enforces | In CI? |
|---|---|---|
| fmt-check | rustfmt | ✅ |
| lint | clippy pedantic, `-D warnings`, unsafe deny | ✅ |
| test | workspace unit + integration (nextest) | ✅ |
| tokens-check | design-token output drift | ✅ |
| icons-check | Lucide icon catalog drift | ✅ |
| contract-check / contract-aggregate-check | slice validity / aggregate freshness (main-only) | ✅ / ✅ |
| secret-check | credential-shaped strings (R9) | ✅ |
| citations-check | x-source vs vendor | ✅ dedicated `citations` job (vendor depth-1) |
| migration-safety-check | migration DROP/ALTER TYPE/RENAME safety (P2.4) | ✅ |
| wire-coverage-check | every implemented endpoint has a wire test (R4) | ✅ |
| comment-check | comment-density ratchet | ✅ |
| realtime-check | rules 2/3 greps | ✅ |
| file-length-check | file-length ratchet | ✅ |
| module-deps-check | layer/import direction | ✅ |
| ui-atomicity-check | one public component per Swift UI file | ✅ |
| scaffold-check | domain scaffolder self-test | ✅ |
| contrast-check / ui-tokens-check | WCAG pairs / no hardcoded styling | ✅ / ✅ |
| swift-lint / shell-check | swift-format / shellcheck | local only / ✅ |
| agents-check | AGENTS.md card + link freshness | ✅ |
| ci-lint | actionlint | ✅ |
| web-check | web build + svelte-check + axe + style audit | ✅ (own job) |

### CI jobs (`.github/workflows/ci.yml`)

| Job | Runner | Verifies | State |
|---|---|---|---|
| branch-name | self-hosted linux | PR branch-name policy | ✅ |
| workspace | self-hosted linux | `make check-linux` | ✅ |
| wasm | self-hosted linux | `dokk-owui` compiles on wasm32 | ✅ |
| server-db | self-hosted linux + postgres | `cargo test -p dokk-server` (PG-gated stores) | ✅ after P0.1 |
| server-smoke | self-hosted linux + postgres | boots binary: signup/signin/PKCE/replay/keys | ✅ |
| web-check | self-hosted linux | web gates | ✅ |

### Test suites

| Suite | Tests | Framework | Gap |
|---|---|---|---|
| dokk-owui | 183 | unit + wire-shape + socket fixtures | — |
| dokk-server | 141 | mock stores + flow + PG-gated | PG tests red in CI |
| dokk-core / dokk-domain / dokk-cli / dokk-local | 34 / 23 / 23 / 15 | unit (+ pty/CLI integration) | — |
| Swift shared | ~25 | XCTest | TD-11: Swift Testing, snapshots, test plans, UI tests missing |
| web | — | Playwright + axe | — |

### Migrations & versioning

| Aspect | State | Gap |
|---|---|---|
| Migration runner | `sqlx::migrate!` on boot; `0001_initial.sql` | — |
| Checksums | sqlx `_sqlx_migrations` journal | — |
| Down migrations | none | policy needed |
| Upgrade-path test | none (only fresh-migrate) | P2.3 |
| Schema drift check | none | P2.2 |
| Expand/contract | none | P2.4 |
| Backup/restore drill | none | P2.5 (Wave E) |
| Release versioning | semver single source (0.1.0), CHANGELOG, Cargo.lock committed | — |
| Wire contract | 9 slices + aggregate `0.14.3-subset.2`, vendor x-source | no per-slice evolution rules |
| Breaking-change detection | **none** (wire, schema, Rust API, FFI surface) | Phase 3 |
| Repo protection | **main unprotected**, no CODEOWNERS, no required checks | Phase 1 |
| Supply chain | no dependabot/renovate, cargo-deny, coverage metric | Phase 4 |

## Plan

### Phase 0 — Green the gate (before any protection)

| ID | What | Kind | Done when |
|---|---|---|---|
| P0.1 | ~~Root-cause the `server-db` CI failures~~ **DONE 2026-12-25**: `folders_pg`/`pins_pg` tests violated the `users` FK (random user_id, no user row inserted) — deterministic, masked because local `make check` skips PG tests without `DOKK_TEST_DATABASE_URL` (Wave B merged with them never run). Fix: `insert_test_user` helper + cross-test DELETEs removed (`fix/server-db-pg-fixtures`) | fix | `server-db` green on main |
| P0.2 | Make `citations-check` real in CI: dedicated job with vendor submodule checked out (keep workspace fast), or formally mark citations main-only-with-vendor | decision + ci | gate actually runs somewhere |
| P0.3 | Close the P0.1 gate hole: `make test-db` target (runs dokk-server suite with `DOKK_TEST_DATABASE_URL` against db-up) + merge-train/checkpoint requires it for server-touching lanes | make + process | PG suite runs at every server-lane checkpoint |

### Phase 1 — Repo rules + merge protection

| ID | What | Kind |
|---|---|---|
| P1.1 | **Branch protection on main** (operator flips via UI/gh — I print exact steps): required status checks (workspace, wasm, server-db, migrations, server-smoke, restore-drill, web-check, citations, ci-lint, supply-chain), no direct pushes, PRs required | repo setting |
| P1.2 | CODEOWNERS: frozen files → integrator; crates/apple/web → lane owners per `docs/agents/` | repo file |
| P1.3 | Pre-commit hook (repo-local `scripts/hooks/pre-commit.sh` + `git config core.hooksPath` — no new tool, P7): block main commits, branch-name check, secret-scan staged files, `rustfmt --check` + `shellcheck` on staged | repo hook |
| P1.4 | CI: add `ci-lint` (actionlint) job + `workflow_dispatch` | ci |
| P1.5 | Thin PR template: gates run? migration? contract change? CHANGELOG? | repo file |
| P1.6 | Wire `prettier --check src/` into `web-check`/CI — script exists in web/package.json but the gate never runs it | make + ci |

### Phase 2 — Versioned migrations (never an un-upgradeable schema)

| ID | What | Kind | Gate |
|---|---|---|---|
| P2.1 | Migration policy (in this doc, binding): forward-only, never edit landed files (sqlx checksums enforce), one logical change per migration, `NNNN_description.sql` no gaps/reuse; **pre-release squashes allowed until first deployment** (dev DB is disposable) | policy | review |
| P2.2 | Schema snapshot gate: `pg_dump --schema-only` → committed `crates/dokk-server/schema.sql`; `make schema-check` fails on drift (catches schema changes outside migrations) | script + gate | CI job `migrations` |
| P2.3 | Upgrade-path test: CI applies all migrations against the **previous release's snapshot** (needs ≥1 tagged release; until then fresh-migrate + squash anchor cadence: squash every ~25 migrations into 0001, upgrade job proves anchor→head) | script + CI | CI job `migrations` |
| P2.4 | Migration safety lint `check-migration-safety.py`: flags `DROP`/`ALTER TYPE`/`RENAME` in a migration once a prior release exists → must be expand/contract across ≥2 releases. Warning pre-cutover, **hard gate post-cutover** | script + gate | CI job `migrations` |
| P2.5 | Backup/restore drill (Wave E): `scripts/db-backup.sh` (pg_dump) + CI restore test: restore last backup → migrate → smoke → PASS | script + CI | Wave E gate |

### Phase 3 — Never-breaking changes

| ID | What | Kind | Gate |
|---|---|---|---|
| P3.1 | **Contract evolution gate** `check-contract-evolution.py`: diff `docs/api/domains/*.json` vs last tag — removed/renamed/type-changed/status-changed field ⇒ **FAIL** unless slice version bump or recorded deprecation window; additive ⇒ PASS (with CHANGELOG line). The central "never breaking" mechanism | script + gate | every PR + release |
| P3.2 | **Wire-compat corpus**: golden recorded responses (rocket-server observations) as fixtures; serde shape-equality tests extending `client_wire.rs`/`realtime_fixture.rs` into `wire-corpus/` — byte-shape regression deterministically | fixtures + tests | CI workspace |
| P3.3 | Version endpoints: server `/api/version` (schema level + contract version + semver), `/health` extended; clients warn on mismatch. Compat rule: additive minor = forward/backward compatible | code | smoke |
| P3.4 | Rust API semver: `cargo-semver-checks` job, baseline from first tag; advisory during 0.x, **hard from 1.0** | ci | CI |
| P3.5 | FFI stability: committed generated-bindings snapshot; `make ffi` diff + flat-types-only lint (no nested containers across UniFFI) | script + gate | CI swift |

### Phase 4 — CI/CD completion

| ID | What | Kind |
|---|---|---|
| P4.1 | Dependabot (weekly, grouped) for cargo + npm + github-actions | repo config |
| P4.2 | `cargo-deny` CI job: MIT-compatible licenses only, advisories, bans (open-source hygiene) | ci |
| P4.3 | Coverage ratchet: `llvm-cov` on dokk-owui + dokk-server; baseline file + `make coverage-check` (same pattern as comment-density) | script + gate |
| P4.4 | Swift test plans + named CI jobs (TD-11): `macos-unit` / `macos-snapshot` / `ios-unit` via `.xctestplan`; snapshots committed → visual-regression gate | ci + tests |
| P4.5 | Gallery snapshot gate (TD-13): Swift GalleryView + web `/gallery` captured per platform | tests |
| P4.6 | XcodeGen projects (TD-12): IDE surface; SwiftPM stays CI core | tooling |
| P4.7 | Optional later: merge queue, release-on-tag workflow, artifact attestation | backlog |

### Phase 5 — Ops + cutover (Wave E, before first deployment)

| ID | What |
|---|---|
| P5.1 | Deploy runbook: backup → migrate → verify → switch binary; rollback = restore + old binary |
| P5.2 | Migration journal + schema snapshot included in every backup |
| P5.3 | Expand/contract becomes mandatory (P2.4 hard gate on); reset freedom ends |

## Target end-state CI matrix

| Job | Runner | What |
|---|---|---|
| branch-name | ubuntu | PR policy |
| workspace (`make check`) | macos | all 19 gates + contract-evolution (P3.1) |
| wasm | ubuntu | wasm32 check |
| swift | macos | ffi + build + macos-unit + macos-snapshot (TD-11) |
| ios-unit | macos | iOS sim tests (TD-11) |
| server-db | ubuntu + pgvector | PG-gated store tests |
| server-smoke | ubuntu + pgvector | booted binary auth flow |
| migrations (P2.2–2.4) | ubuntu + pgvector | fresh + upgrade-path + schema-drift + safety lint |
| citations (P0.2) | ubuntu | vendor-checked-out citation validation |
| web-check | ubuntu | web gates + gallery snapshots (TD-13) |
| supply-chain (P4.1/4.2) | ubuntu | dependabot + cargo-deny |
| coverage (P4.3) | ubuntu | llvm-cov ratchet |
| semver (P3.4) | ubuntu | cargo-semver-checks (hard at 1.0) |
| restore-drill (P2.5) | ubuntu + pgvector | backup restore → migrate → smoke (Wave E) |

### P1.1 operator recipe (GitHub settings — cannot be done from the repo)

The merge train pushes directly to main (no PRs), so classic require-PR
protection would break it. Recommended: a **Ruleset** with the operator as
bypass actor — enforcement for everyone else, self-enforced bar for the train:

1. Repo → Settings → Rules → Rulesets → New ruleset, name `main-protect`,
   Enforcement: Active, target branches: `main`.
2. **Require status checks to pass**: workspace, wasm, server-db, migrations,
   server-smoke, restore-drill, web-check, citations, ci-lint, supply-chain.
3. **Bypass list**: add the operator account (push allowed, checks trusted —
   the checkpoint gate remains the real bar).
4. **Restrict deletions** + **block force pushes**.
5. When collaborators join: remove the bypass actor; at that point the
   integrator either keeps the trusted push role or the train moves to PRs.

## Decision points for the operator

| ID | Decision | Recommendation |
|---|---|---|
| D1 | Enable protection only after Phase 0 green? | **Yes** — protecting a red main freezes the train |
| D2 | Dependabot vs Renovate | **Dependabot** — grouped, zero-config, P7 |
| D3 | Coverage ratchet thresholds + baseline timing | ratchet from current %, +1%/wave — never below baseline |
| D4 | Squash anchor cadence | every ~25 migrations or per release, whichever first |
| D5 | Contract evolution: hard-fail now or at first release | hard-fail once a slice ships with a release tag; warning during port |
| D6 | Pre-commit hook via repo-local `core.hooksPath` (no new tool) | **Yes** — matches gate.sh style |

## Progress log (2026-12-25 wave)

| Item | Status |
|---|---|
| P0.1 server-db red (FK fixtures) | ✅ merged main `53d59ba`, CI green on main |
| P0.2 citations job (vendor depth-1 checkout) | ✅ `chore/stability-wave-1` |
| P0.3 `make test-db` + merge-bar amendment (CLAUDE.md, _invariants) | ✅ |
| P1.1 ruleset (operator UI) | ⏳ recipe above, operator action |
| P1.2 CODEOWNERS / P1.3 pre-commit hook / P1.4 actionlint job / P1.5 PR template / P1.6 prettier gate | ✅ |
| P2.2 schema snapshot + P2.4 migration safety lint (+ CI `migrations` job) | ✅ |
| P4.1 dependabot / P4.2 cargo-deny (+ `publish=false` root fix) | ✅ |
| TD-11 unit jobs + test plans; TD-12 XcodeGen; TD-13 galleries | ✅ landed; snapshot CI still deferred (TD-11) |
| P2.5 restore drill (`scripts/db-backup.sh`, `db-restore.sh`, `restore-drill.sh`, `make restore-drill`, CI `restore-drill`) | ✅ local green; CI job unproven until billing is restored |
| P5.1 deploy runbook / P5.2 journal in every backup | ✅ `docs/ops-runbook.md`; not yet run against a host |
| P2.4 / P5.3 hard gate | ✅ mechanism: committing `crates/dokk-server/deployed-migration` at first deployment enforces it; marker not committed (nothing deployed) |
| P2.3 upgrade-path / P3.x / P4.3+ coverage | deferred (release tag / next waves) |
| GitHub Actions billing | ❌ jobs do not start until the operator fixes Billing & plans |
| GitHub Actions CI workflow | rewritten to the self-hosted Linux runner; macOS/Swift jobs removed; snapshot landed main `25b821c` |
| Self-hosted Linux CI | ✅ landed main `25b821c`: `make check-linux`, runner labels, local Postgres; macOS jobs local-only |

## Rollout order

P0 (green + citations real) → D1 → P1 (protection/hooks/CODEOWNERS) → P2
(migrations machinery) → P3 (never-breaking gates) → P4 (CI extras, TD-11/12/13) →
P5 (Wave E ops). P2.4 hard gate + P5 activate at first deployment, not before.
