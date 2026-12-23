# SPIKE — Skills, AGENTS.md, and a token-efficient worker kit for Dokk

Date: 2026-12-23
Mode: timeboxed web research; repo read-only. No repo files were modified.
Inputs read: `docs/plans/full-client-port.md` §5.1–5.2, §6/6.1/6.2; `docs/plans/audit-2026-12-23.md` §1–2; `.claude/agents/*.md`; `.claude/commands/*.md`.

## 0. Executive summary

- **Borrow the checklists and review method, not heavy orchestration.** The strongest material is Trail of Bits' `rust-review`, GitLab's `rust-unsafe-ffi-review`, Google's `unsafe_rust_review`, Anthropic's `claude-code-security-review`, OWASP's mobile code-review play, and the Swift concurrency skills. Only Trail of Bits has a full worker/judge machine; Dokk's lane budget and existing `/owui-check` style favor compact, read-only checklists.
- **Write `/secret-scan` and `/auth-review` fresh.** No community skill knows Dokk's vendor PKCE contract (43-char `code_challenge`, 32–256-char `state`, explicit-port `127.0.0.1` callback, refresh-replay revocation, `user-join` socket rotation), R9 fixture scrub, or zero-secret policy. Wrap deterministic tools (gitleaks/stdlib scanner) and use LLM judgment only for context/scrub.
- **Adapt `/ffi-safety`, `/dep-audit`, `/swift-concurrency`.** Rust unsafe/FFI skills give strong ANSSI/nomicon/Miri checklists; dependency skills give the `cargo-deny`/`cargo-audit`/`cargo-vet` matrix; Swift skills give Swift 6 isolation rules. Dokk-specific additions: UniFFI flat types/callbacks/runtime, rustls-only TLS + WASM check, and the UniFFI-to-`AsyncStream` bridge.
- **Per-crate `AGENTS.md`: 30–60 lines, human-authored, pointers not copies.** There is evidence that redundant context files raise cost (up to ~19%) without significant success gains; keep only what the model cannot infer. Root `AGENTS.md` should be a thin pointer; per-crate files carry ownership, seams, gates, stop conditions.
- **Claude Code does not read `AGENTS.md` when `CLAUDE.md` exists (default).** Since Dokk has `CLAUDE.md`, per-crate `AGENTS.md` must be explicitly referenced in worker job cards/subagent prompts (or auto-loaded via a per-crate `CLAUDE.md` import). Non-Claude tools (Codex/Cursor) auto-read nested `AGENTS.md`.
- **Encode the worker kit around four token levers:** prompt-by-reference, schema-enforced outputs, effort/model tiering with explicit budgets, and artifact handoff (files + summaries) with a hard escalation rule (2 gate/schema failures → higher tier, never blind retry).

---

## 1. Community Claude Code skills worth borrowing

### 1.1 What exists

The `anthropics/skills` repo is an authoring reference, not a security-skill catalog: it contains `spec/`, `template/`, and document/creative/development example skills. Anthropic's security-specific public artifact is `anthropics/claude-code-security-review` (MIT) plus Claude Code's built-in `/security-review`. Awesome lists (`hesreallyhim/awesome-claude-code`, `travisvn/awesome-claude-skills`, `ComposioHQ/awesome-claude-skills`, `VoltAgent/claude-code-skills`) are useful for discovery only; third-party skills should be treated as untrusted code/instructions (they can request broad `allowed-tools`).

| Candidate | URL | What to borrow | Decision for Dokk |
|---|---|---|---|
| Anthropic Agent Skills spec/template | https://github.com/anthropics/skills · https://agentskills.io/specification.md | `SKILL.md` anatomy, progressive disclosure, reference files/scripts, description as trigger | **ADOPT format**; no security skill to borrow. Keep repo's short-command shape for checklist skills or wrap in `.claude/skills/<name>/SKILL.md` if bundling scripts/references. |
| Anthropic security review (`/security-review`, GitHub Action) | https://github.com/anthropics/claude-code-security-review · https://code.claude.com/docs/en/security-review | Diff-aware scope, vulnerability categories (auth/authz, secrets, crypto, injection, supply chain), false-positive filtering, JSON results artifact, exclude dirs | **ADAPT** as baseline security pass / input to `/lane-review`. It warns it is not hardened against prompt injection; keep reviewer read-only and only run on trusted diffs. |
| Trail of Bits `rust-review` | https://github.com/trailofbits/skills/tree/main/plugins/rust-review/skills/rust-review · https://trailofbits.com/skills/rust-review/ | Capability-gated clusters (unsafe-boundary, memory-safety, panic-DoS, concurrency-locking, async, info disclosure); worker→dedup→FP-judge; findings artifact schema; "don't trust `// SAFETY:` naively" | **ADAPT checklist, reject 13–23-worker pipeline** for routine lanes; use deep pipeline only for periodic security audits. |
| GitLab `rust-unsafe-ffi-review` | https://gitlab.com/gitlab-org/ai/skills/-/blob/main/skills/rust-unsafe-ffi-review/SKILL.md | ANSSI rules: `SAFETY:` notes, narrow unsafe, `#[repr(C)]`, null checks, panic guards at extern, ownership transfer docs, Miri/clippy/geiger/audit, merge checklist | **ADAPT** into `/ffi-safety`; add UniFFI-specific checks. |
| Google `rust-skills/unsafe_rust_review` | https://github.com/google/rust-skills/blob/main/unsafe_rust_review/SKILL.md | "Every unsafe boundary creates proof obligations"; safety comments are unverified hypotheses; classify facts/preconditions; reject folklore like "pointer is valid" | **ADAPT** as reviewer reasoning discipline for `/ffi-safety` and `/lane-review`. |
| Swift concurrency skills | https://github.com/twostraws/Swift-Concurrency-Agent-Skill · https://github.com/Dimillian/Skills/blob/main/swift-concurrency-expert/SKILL.md · https://github.com/AvdLee/Swift-Concurrency-Agent-Skill · curated: https://github.com/twostraws/swift-agent-skills | Swift 6 isolation, actors, Sendable, `@MainActor`, migration patterns, common concurrency bugs | **ADAPT** into `/swift-concurrency`; add Dokk bridge/cancel/stale-state rules from A22/A24. |
| Rust dependency audit skill | https://github.com/terrylica/cc-skills/blob/main/plugins/rust-tools/skills/rust-dependency-audit/SKILL.md · https://github.com/GeorgiosDelkos/agent-setup/blob/main/claude/skills/rust-dependency-audit/SKILL.md | Four-tool matrix (`cargo-audit`, `cargo-deny`, `cargo-vet`, `cargo-outdated`); single-gate `cargo deny check` covering advisories/licenses/bans/sources | **ADAPT** into `/dep-audit`; add maintenance/typosquatting, rustls-only, WASM, macOS-only isolation. |
| OWASP secure-agent-playbook mobile code review | https://github.com/OWASP/secure-agent-playbook/blob/main/plugins/code-security-skills/plays/mobile-code-review.md | Source-only review mapped to MASVS/MASTG: persistence, crypto, auth/PKCE, networking, platform surface, code/deps | **ADAPT** as `/auth-review` + `/secret-scan` grounding and OWASP mapping language. |
| OWASP ASVS skill (`agamm/claude-code-owasp`) | https://github.com/agamm/claude-code-owasp | ASVS 5.0 + Top 10 references; mappable report style | **OPTIONAL reference**; verify freshness before borrowing text. |
| Secret scanning tools/skills | https://github.com/gitleaks/gitleaks | `gitleaks git`/`dir`/`stdin`, `.gitleaks.toml`, `--redact`, baseline, pre-commit, MIT | **WRAP as deterministic probe** in `/secret-scan`; keep stdlib/grep fallback if gitleaks unavailable. |

### 1.2 What to write fresh vs adapt

- **Write fresh — `/secret-scan`:** Dokk R9 fixture scrub is app-specific (tokens, emails, names, chat/message content, titles, file paths, avatars, server URLs), and the repo mandates zero secrets in argv/logs/errors/fixtures. Do not depend on a community skill; use a deterministic script + redacted gitleaks + LLM context pass.
- **Write fresh — `/auth-review`:** Needs vendor PKCE flow and audit findings A4/A5/A8/A14/A21/A27: exact request shape, `code_challenge` 43 chars, `state` 32–256 `[A-Za-z0-9_-]`, loopback explicit port, no browser markers, state validated before success page, refresh single-flight/idempotent `request_id`/token preservation, refresh replay revokes session, socket `user-join` rotation, `session:refresh` is browser-only.
- **Adapt — `/ffi-safety`:** Borrow ANSSI/Rustonomicon/UniFFI rules from Trail of Bits/GitLab/Google; write Dokk rules for flat `Dokk*` records, `dokk-core` unsafe exceptions, callbacks over UniFFI, no `block_on` inside runtime, cancellation, and platform gates (R5–R7).
- **Adapt — `/dep-audit`:** Borrow the tool matrix; add Dokk gates: license allowlist, `Cargo.lock`/pinned revisions, rustls-only TLS (no native-tls/openssl), `wasm32` check for `dokk-owui`, no macOS-only deps in shared crates, spike adoption verdict.
- **Adapt — `/swift-concurrency`:** Borrow Swift 6 guidance; write Dokk specifics: `@Observable @MainActor` view models, `.task(id:)`, task storage/cancel, stale-result guards, UniFFI callback → `AsyncStream` bridge with `onTermination`, empty ≠ error (A22/A24).

### 1.3 Our existing skill/agent format

- `.claude/agents/*.md`: YAML frontmatter (`name`, `description`, `model`, `tools`), 47–79 lines: role, exact ownership, non-negotiable rules, workflow/gates, report. `reviewer` is read-only and outputs numbered findings with `file:line`.
- `.claude/commands/*.md`: frontmatter `description`; `$ARGUMENTS`; numbered procedure; `/owui-check` uses grep probes, pass/fail table with `file:line` evidence, numbered FAIL findings, and "state which probes could not run".
- **Recommendation:** make the five security skills match `/owui-check`: frontmatter description, read-only default, deterministic probes first, evidence table, explicit skipped checks, never echo secret values. Keep as `.claude/commands/<name>.md` for short checklists (consistent with `/owui-check`); if a skill needs `scripts/` or long `references/`, use `.claude/skills/<name>/SKILL.md` and progressive disclosure. Official skill guidance: describe what/when in frontmatter, keep `SKILL.md` <500 lines, supporting files load on demand, combined description truncates at 1,536 chars, `allowed-tools` should be narrow. Do not grant broad `Bash` to read-only security skills; pre-approve only specific probes.

---

## 2. AGENTS.md convention and per-crate structure

### 2.1 Evidence and standard

- **agents.md** (https://agents.md/): standard Markdown, no mandatory sections; multi-package repos use per-component files; "the closest AGENTS.md to the edited file wins; explicit user chat prompts override everything." Suggested topics: project overview, build/test commands, code style, testing, security considerations.
- **GitHub study of 2,500+ files** (https://blog.github.com/ai-and-ml/github-copilot/how-to-write-a-great-agents-md-lessons-from-over-2500-repositories/): effective files cover commands, testing, project structure, code style, git workflow, boundaries; put runnable commands early; use clear "always / ask / never" boundaries.
- **HumanLayer guidance** (https://www.humanlayer.dev/blog/writing-a-good-claude-md): shorter is better (under ~60–300 lines; many strong files <60); use pointers, not copies; don't ask the model to do a linter's job; include only what is universally applicable and not discoverable from code.
- **CTXbench study** (https://arxiv.org/html/2602.11988v3): human-written context files gave only a small, non-significant resolution gain (~2.4%) while increasing cost (up to ~19%); LLM-generated files dropped slightly and raised cost ~20–23%. Redundancy is the core issue; focus on non-standard practices not already in README/code. This directly supports Dokk's 30–60 line, pointer-only AGENTS.md and argues against auto-generated architecture essays.
- **Claude Code memory behavior** (https://code.claude.com/docs/en/memory.md): `CLAUDE.md` wins by default; if a repo has both `AGENTS.md` and `CLAUDE.md`/`CLAUDE.local.md`, Claude reads only `CLAUDE.md` unless instruction-file setting is `claude-md-and-agents-md` or `AGENTS.md` is imported. Nested `CLAUDE.md` loads on demand when a file in that subdirectory is read/edited. `@path` imports load alongside the importing file (max depth 4). Keep `CLAUDE.md` under ~200 lines.
- **Subagent interaction** (https://code.claude.com/docs/en/sub-agents): subagents load `CLAUDE.md` hierarchy by default (unless `omitClaudeMd: true`) but do not see main conversation history; skills only preload if `skills` is set. Therefore per-crate `AGENTS.md` is not automatically in a Claude Code subagent's context. Put "Read `crates/<crate>/AGENTS.md` first" in job cards/agent role prompts (and, optionally, add a one-line per-crate `CLAUDE.md` containing `@AGENTS.md` if automatic loading is desired).

### 2.2 Recommended structure and length

- **Root `AGENTS.md`** (optional but standard-friendly): 3–8 lines. Point to `CLAUDE.md` as authority and list the per-crate files. Do not duplicate playbook content. For Claude Code the root `CLAUDE.md` remains the loaded file; for Codex/Cursor the root `AGENTS.md` gives an entry point.
- **Per-crate `crates/*/AGENTS.md` and `apple/AGENTS.md`:** 30–60 lines each, human-authored. Sections, in order:
  1. Scope and authority (one line; precedence).
  2. Read first (paths only; no pasted rules).
  3. Own / Never touch (R1 + R2 frozen list).
  4. Seams and exemplars (module seam, pattern, exemplar path; boundaries such as WASM/no-UniFFI/tokens-only).
  5. Gates (copy-paste commands; `make check` as merge gate).
  6. Stop/escalate (shared-file, missing FFI, missing token, ambiguous contract, security review, tier escalation).
  7. Security (zero-secrets rule, Keychain/0600, redaction).
  8. Report format.
- **Do not include:** the five OWUI rules verbatim (link to `CLAUDE.md`), full architecture prose (the model can read code), exhaustive style rules (clippy/rustfmt/swiftformat own them), or task-specific instructions.
- **Precedence:** `CLAUDE.md` global non-negotiables > `docs/agents/_invariants.md` (R1–R9) > closest `AGENTS.md` local ownership/seams/gates > `docs/agents/<domain>.md` lane context. If local guidance conflicts, stop and escalate to integrator.
- **Path note:** existing `swift-apple.md` references `apple/Shared/Bindings`; plan §4 lane 1.5 moves bindings to `apple/Bindings/` and binary target to `apple/Binaries/DokkCore.xcframework`. Update agent prompt and `apple/AGENTS.md` after 1.5 lands; do not duplicate stale paths.

### 2.3 Template (30–60 lines; replace `<...>`)

```markdown
# AGENTS.md — <crate or app> (<one-line purpose>)

Authority: `CLAUDE.md` (five OWUI rules, lint/unsafe policy, git rules) >
`docs/agents/_invariants.md` (R1–R9) > this file > lane/domain pack.
Closest `AGENTS.md` wins for local conventions; never override global rules.

## Read first (by reference, do not paste)
- `CLAUDE.md` — contract rules, lint policy, git workflow.
- `docs/agents/_invariants.md` — R1–R9; `docs/agents/<domain>.md` if assigned.
- `docs/api/domains/<d>.json` + `docs/api/openapi-subset.json` — wire contract.
- Then only the files you need below; do not tour the repo.

## Own
- `path/to/src/**` — <what belongs here>.
- `path/to/tests/**` — tests/fixtures; scrub fixtures per R9.

## Never touch (R2 frozen — integrator only)
- Other crates/app dirs; all `Cargo.toml`, `Cargo.lock`, `Package.swift`;
  `lib.rs`/`mod.rs`/`main.rs`; `DokkBridge.swift`; `design/tokens.json`;
  aggregate contract; `Makefile`; `ci.yml`; `scripts/**`.
- Need a frozen edit → stop and message integrator; never resolve conflicts.

## Seams and exemplars
- <seam entry point> — <rule>. Copy pattern from `<exemplar path>`.
- <boundary rule, e.g. WASM-ready / flat FFI / DokkTheme / cfg macOS>.
- No client-side orchestration; server owns MCP/RAG/subagents.

## Gates (all must pass before reporting)
```sh
<per-crate fmt/clippy/test/build commands>
<grep for hardcoded values or secrets, if relevant>
```
`make check` is the merge gate. Red gate = do not commit.

## Stop / escalate
- Ambiguous contract/field → `needs_human`; never invent fields.
- Shared file/dep need → integrator. Missing FFI capability → rust-core.
- Missing token → design-system. Missing bindings → `make ffi`.
- Security-sensitive/unsafe/auth/FFI change → run `/ffi-safety` or `/auth-review`.
- Two gate/schema failures or `maxTurns` hit → escalate tier; never blind retry.

## Security
- Zero secrets in code/tests/fixtures/logs/argv/errors (R9); redact Debug.
- App tokens: Keychain. CLI tokens: 0600 atomic file, `--api-key-stdin`.

## Report
- Files changed, contract rules touched, gates run + outcomes, risks/open items.
```

### 2.4 Per-crate fill-in

| File | Own core | Seams / exemplars | Gates | Escalate |
|---|---|---|---|---|
| `crates/dokk-owui/AGENTS.md` | `src/resources/<d>.rs`, `auth.rs`, `completions.rs`, `realtime.rs`, `socketio.rs`, `transport.rs`, `chats.rs`, `tests/fixtures/<d>/` | Async `Transport` trait; WASM-ready, no UniFFI/macOS deps; DAG flatten in `chats.rs`; auth split; completions always `chat_id,id,session_id,stream:true` | `cargo fmt/clippy/test -p dokk-owui`; `cargo check -p dokk-owui --target wasm32-unknown-unknown`; `make contract-check` | Wire ambiguity → `needs_human`; frozen/shared → integrator; auth → `/auth-review`; realtime/FFI seam → T1 |
| `crates/dokk-core/AGENTS.md` | `src/ffi/<d>.rs`, dispatch, session/Keychain cfg-apple, `uniffi-bindgen` bin, `uniffi.toml` | Flat `Dokk<Name>` records only; no async traits/generics/owui internals; `DokkError::Unimplemented` stubs; callback `Send+Sync`; cancellation | `cargo check/clippy/test -p dokk-core`; bindgen smoke; `make ffi` | Missing owui capability → rust-core; unsafe → `/ffi-safety`; frozen → integrator |
| `crates/dokk-cli/AGENTS.md` | `src/cmd/<d>.rs`, `src/client.rs`, `config.rs`, `main.rs` (frozen after 0.5) | 0600 atomic temp+rename; redacted Debug; `--api-key-stdin`/hidden prompt; Ctrl-C cancellation; no argv secrets; `dokk status` refreshes | `cargo fmt/clippy/test -p dokk-cli`; secret grep; `make check` | Auth → `/auth-review`; CLI auth helper → rust-core; frozen → integrator |
| `crates/dokk-local/AGENTS.md` | `src/{git,pty,ollama,error}.rs`, tests | Every module `#[cfg(target_os="macos")]`; fixed deps `gix`, `portable-pty`, `reqwest` rustls-only; no UniFFI; no rocket-server calls; tempdir tests | `cargo fmt/clippy/test -p dokk-local`; `cargo check -p dokk-local --target aarch64-apple-darwin`; non-mac cfg-out note | New dep → integrator + `/dep-audit`; FFI need → rust-core |
| `apple/AGENTS.md` | `Shared/Features/<D>/**`, `Shared/DokkBridge.swift`, `macOS/`, `iOS/`, `apple/Tests/**`; `Shared/Theme/DokkTheme.swift` generated | Generated bindings + XCFramework only; `DokkTheme` tokens only; `@Observable @MainActor`; task cancel/`.task(id:)`; empty≠error; no networking/FFI in View bodies | `swift build --package-path apple`; `xcodebuild` macOS/iOS; token grep; `/swift-concurrency` checks | Bindings missing → `make ffi`; token missing → design-system; missing FFI → rust-core |

**Rollout validation:** since context-file evidence is mixed, treat AGENTS.md as an experiment. Write human-authored first; run 3 representative lane cards before/after; compare gate pass rate, review findings, and token/steps; prune anything that does not pay for itself.

---

## 3. Token-efficiency patterns for multi-model swarms

### 3.1 Published guidance to encode

| Source | Lesson for the worker kit |
|---|---|
| Anthropic, **Effective context engineering** (https://www.anthropic.com/engineering/effective-context-engineering-for-ai-agents) | Context is a finite budget; aim for the "smallest possible set of high-signal tokens." Prefer just-in-time retrieval via lightweight identifiers (paths, links) over preloading. Use progressive disclosure; subagents isolate deep work and return a condensed summary; compact/clear stale tool output. |
| Anthropic, **Multi-agent research system** (https://www.anthropic.com/engineering/multi-agent-research-system) | Every subagent brief needs objective, output format, tools/sources, and task boundaries. Give explicit numeric budgets ("simple fact-finding: 1 agent, 3–10 tool calls"). Fan out 3–5 subagents for independent work. Agents store work externally and pass lightweight references. Prompt engineering is the primary lever; multi-agent uses ~4–15x tokens. Evaluate outcomes, not turn-by-turn. |
| Claude Code **Skills** docs (https://code.claude.com/docs/en/skills) | Only description loads at startup; full body on invoke; supporting files on demand; keep `SKILL.md` <500 lines; `allowed-tools`; `context: fork`; `model`/`effort`; description truncates at 1,536 chars. Put reference material in files, not the skill body. |
| Claude Code **Subagents** docs (https://code.claude.com/docs/en/sub-agents) | Subagents do not see main conversation history; isolate noisy exploration; only summary returns. Frontmatter supports `model`, `effort`, `maxTurns`, `tools`, `skills`, `isolation`, `memory`, `omitClaudeMd`. Keep descriptions short (15k combined token warning). `skills` preload injects full text; use sparingly. |
| Claude Code **Best practices** (https://code.claude.com/docs/en/best-practices) | Keep `CLAUDE.md` short; only write what the model cannot find from code. Skills are lighter than `CLAUDE.md`. Subagents cost tokens; use haiku for simple jobs, read-only tools for reviewers; ask for short summaries. Watch `/usage`; prune high-cost skills. |
| Anthropic **Structured outputs** (https://platform.claude.com/docs/en/build-with-claude/structured-outputs) | JSON Schema `output_config.format` / strict tool use makes responses parseable; schema compilation adds latency/tokens and schema changes invalidate prompt cache. Check stop reason; some constraints (string lengths) are not enforced—validate in code. For Claude Code subagents, specify a tiny JSON contract and validate with a script (harness has no `output_config` field). |
| **AGENTS.md/context-file studies** (links in §2.1) | Keep context files minimal, non-redundant, human-written; measure cost and outcomes; avoid auto-generated overviews. |
| **Anthropic, Building effective agents** (https://www.anthropic.com/engineering/building-effective-agents) | Start simple; add orchestration only when measured gains justify cost. Tools/prompts need example usage, edge cases, clear boundaries. |

### 3.2 Patterns to encode

1. **Prompt-by-reference, with a complete-enough job card.** Prompts list 3–5 exact paths (`AGENTS.md`, invariants, domain pack, contract, exemplar) and the decision summary; never paste contracts or docs. Because subagents lack parent history, "as discussed" is forbidden: include the chosen design decisions and references. Use `docs/agents/<d>.md` as the pulled context pack.
2. **Artifact handoff.** Workers write `findings/*.json`/`.md`, `report.md`, `needs_human.md` in their worktree/scratch dir and return a 5–10 line summary + paths. This follows Anthropic's multi-agent guidance and Trail of Bits' findings-index pattern; avoids dumping file contents through the parent context.
3. **Schema-enforced outputs.** Define small JSON schemas for machine-checked outputs:
   - Wire verifier: `{verdict: "PASS"|"FAIL"|"NEEDS_HUMAN", mismatches: [{endpoint, field, expected, actual, contract_ref}], skipped: []}`.
   - Reviewer: `{verdict: "APPROVE"|"REQUEST_CHANGES", findings: [{category, file, line, issue, fix}], non_blocking: [], checks_run: []}`.
   - Contract miner: `{domain, endpoints: [...], needs_human: [...]}` with `x-source` citations.
   Validate with a stdlib script. If invalid twice → escalate or return `needs_human`; never parse free-form prose.
4. **Effort/model tiering with budgets.** Align with plan §5.1:
   - T0 main: orchestration, frozen files, merge train.
   - T1 opus/sonnet high: realtime/socket.io, transport seam, FFI streaming/session, Phase 0 restructures.
   - T2 sonnet medium (low for CRUD): domain clients, FFI CRUD, interactive UI.
   - T3 haiku low, `maxTurns` 10–15: contract mining, CLI subcommands, read-only screens, fixture scrubbing, context packs. Do not use haiku for auth/FFI/unsafe/ambiguous contracts.
   - T4 sonnet low, read-only, `tools: Read, Grep, Glob, Bash`: wire verifier, five-rules reviewer, security checklist review.
   Give numeric budgets: "≤10 tool calls" / "≤1 retry"; fan out 3–5 only for independent lanes. Use `effort` and `model` frontmatter rather than hoping the prompt sets effort.
5. **Escalation rubric (haiku failure signals).** Escalate same card to sonnet (or T2→T1) on any of:
   - Two gate failures (existing policy) or two schema-validation failures.
   - `maxTurns`/budget exhausted; repeated tool errors or context misses.
   - Needs a frozen/shared file edit; ambiguous contract or missing field → `needs_human` (not tier escalation).
   - Security-sensitive work: auth/PKCE, FFI/unsafe, token storage, dependency adoption, release gates.
   - Cross-file reasoning, multi-module refactor, or UI interactivity beyond read-only.
   - Hallucinated fields/endpoints or contradictory contract evidence.
   **Before escalating, fix the brief if ambiguity/overlap is the cause** (Anthropic found weak briefs cause duplicate work and gaps). Pass: original job card, failure logs, files touched, schema errors, and what was tried. Never blind-retry.
6. **Prompt/copy hygiene.** Each worker brief follows: objective, read-first refs, owned/frozen paths, output schema/artifact path, allowed tools, numeric budget, gate command, escalation rule, report format. Add one canonical example per job type instead of exhaustive edge cases.
7. **Cache/context discipline.** Keep stable prefixes (invariants) and avoid changing schemas within a session (invalidates prompt cache). Skills: load only needed ones; for T3 use `skills` preload only if essential. Verifiers read diffs, not whole files. Coverage and secret greps are scripts, not LLM calls. Use `/usage` to find high-cost skills/subagents; use `omitClaudeMd` only if the job card embeds the needed invariants.
8. **Evaluation.** Start with a small set of representative cards; score deterministic gates first, then a rubric judge or end-state check. Track tokens/steps per successful card. The multi-agent research post found token usage explains much of outcome variance; measure rather than assume.

### 3.3 Anti-patterns

- Pasting whole contract packs into every prompt; inlining `CLAUDE.md` or `AGENTS.md` per job.
- Retrying haiku with the same prompt or just "try harder".
- Letting workers return full file dumps instead of summaries + artifact paths.
- Preloading every skill / using broad `allowed-tools`.
- Using a 13–23 worker security pipeline on every lane diff.
- Assuming subagents share the parent's conversation or know "the decision we made".

---

## 4. Security skill checklists

### 4.1 Shared output contract

Each skill is **read-only by default**, runs deterministic probes before LLM judgment, and emits:

```text
| Check | Verdict | Evidence |
|------|---------|----------|
| <ID> <short name> | PASS/FAIL/NEEDS_HUMAN/N/A | path/file:line — one-line reason |

Findings (blocking, numbered): <ID> path/file:line — what, why, minimal fix
Skipped checks: <probe> — why it could not run
```

Rules: never echo full secret values (redact to prefix/suffix); never mark PASS without evidence; a secret hit is blocking immediately; mark unverifiable items `skipped`/`NEEDS_HUMAN`, not PASS. Map each item to the cited standard in the report footer.

### 4.2 `/secret-scan`

**Grounding:** OWASP MASVS-STORAGE-2 ("prevents leakage of sensitive data"), MASVS-PRIVACY-1 (minimize data), ASVS 5.0 V14 Data Protection (14.1.1 identify sensitive items; 14.1.2 log protection; 14.2.2 purge after use; 14.2.4 logging controls; 14.3.1 clear client storage on session end), R9, audit A9–A11.

**Checklist:**

- [ ] **S1 Scope.** Scan staged/unstaged changes and `git diff main...HEAD`; include new fixtures, tests, logs, docs, and any new scratch files. Full-history scan only for adoptions/release audits.
- [ ] **S2 Deterministic scan.** Run redacted gitleaks or stdlib probe over the diff/files for: `sk-...` API keys; `Bearer ` tokens; JWT (`eyJ...`); `tskey-` Tailscale keys; `-----BEGIN ... PRIVATE KEY-----`; PKCE verifier/challenge (43 / 43–128 base64url); session IDs/refresh tokens; `.env` key-value patterns; loopback auth codes; server URLs. Allowlist only reviewed false positives.
- [ ] **S3 R9 fixture scrub.** No access/refresh tokens, emails, names, chat/message content, titles, file paths, avatars, or real server URLs in fixtures or snapshots. Fake values must be obviously fake and non-functional.
- [ ] **S4 No argv/env secrets.** API keys never in argv; CLI uses `--api-key-stdin`/hidden prompt; env fallback either wired with precedence tests or removed (`.env.example` placeholders only). No token in process command lines.
- [ ] **S5 Redaction.** `Debug`/`Display` impls redact tokens; error snippets scrub token-shaped strings and token fields; logs are status-only; no `Authorization` headers or full request/response bodies in logs; no tokens in URL query strings (RFC 9700 §4.3.2).
- [ ] **S6 At-rest storage.** Apple sessions in Keychain; CLI credential file created atomically with mode 0600 (temp + rename); no plaintext fallback (`UserDefaults`, world-readable file); clear on logout/session end (ASVS 14.3.1).
- [ ] **S7 Repo hygiene.** `.gitignore` excludes `.env`, key material, local credential files; no real secrets in tests/docs; secret grep runs in CI/pre-commit.
- [ ] **S8 Output.** Report findings with redacted evidence and file:line; any hit is blocking.

**Must catch:** (1) deterministic diff/history scan with redaction; (2) R9 fixture/PII scrub; (3) no secrets in argv/logs/errors/URLs/storage and redacted Debug.

### 4.3 `/auth-review`

**Grounding:** MASVS-AUTH-1 (secure auth/authz protocols; enforcement server-side), MASVS-STORAGE-1 (securely store sensitive data), MASVS-NETWORK-1, ASVS 5.0 V6 Authentication, V7 Session Management (7.1.1/7.3.1–2 timeouts; 7.2.1–4 token handling; 7.4.1–5 logout/revocation), V9 Self-contained Tokens, V10 OAuth & OIDC (10.1.1–2; 10.2.1–3; 10.4.1–9/11/14), V14 Data Protection; RFC 8252 §6, §7.3, §8.3, §8.9, §8.12; RFC 9700 §2.1.1, §2.2.2, §4.1.3, §4.3.2, §4.14; audit §1 and A4/A5/A8/A14/A21/A27.

**Dokk vendor flow facts to assert:** request `{name, redirect_uri, state, code_challenge}` (extra fields forbidden); state 32–256 `[A-Za-z0-9_-]`; `code_challenge` exactly 43; approve URL `/auth/sessions/{id}`; exchange `{session_id, code, code_verifier, redirect_uri}`; credentials include `session_id, token, token_type: "Bearer", expires_at, refresh_token, refresh_expires_at`; access token 15 min; refresh `{refresh_token, request_id?}` idempotent; replay outside retry window revokes session; native detection rejects `Origin`, `Referer`, `Sec-Fetch-*`, `X-WebUI-Client: browser`, session cookies; Socket.IO connects with access JWT and rotates via `user-join {auth:{token}}`; `session:refresh` is browser-cookie-only.

**Checklist:**

- [ ] **A1 PKCE.** Public client uses authorization code + PKCE S256; `code_verifier` 43–128 high-entropy chars from CSPRNG; `code_challenge` exactly 43 chars; no `plain`; challenge bound to each transaction; verifier never logged/stored in fixtures.
- [ ] **A2 Loopback redirect.** `http://127.0.0.1:<explicit port>` (IP literal, no `localhost`), no userinfo/query/fragment; listener binds loopback only; opened for the request and closed after; callback path `/callback`; loop until a valid `GET /callback`; full request read; state validated **before** success page; no first-connection acceptance race.
- [ ] **A3 State.** High-entropy, server-accepted charset/length, single-use, transaction-bound; reject missing/mismatched state; callback CSRF considered; no state in logs.
- [ ] **A4 No browser markers / system browser.** Requests carry no `Origin`, `Referer`, `Sec-Fetch-*`, `X-WebUI-Client`, or session cookies; assert with a test. Open the approval URL in the system browser, never an embedded WebView; RFC 8252 §8.12 prohibits embedded user-agents.
- [ ] **A5 Exchange and expiry.** Exchange uses the real `session_id` (never fabricated — A5), one-time/short-lived code, exact redirect URI; expiry units are explicit (seconds vs milliseconds; no heuristic — A4); store `refresh_expires_at`; only contract fields used; `session_id` required for completions.
- [ ] **A6 Refresh.** Single-flight per session (async lock); idempotent `request_id`; preserve existing refresh token if response omits a new one; treat replay/revocation as session loss; absolute refresh expiry; refresh succeeds across the 15-min boundary (clock-injectable tests); 401/stale access token triggers one refresh then re-auth; never use browser-only `session:refresh`.
- [ ] **A7 Socket auth.** Realtime uses only the PKCE session token (never `sk-...`); CONNECT auth dict `{token}`; in-place rotation on `user-join`; reconnect uses fresh token with backoff/jitter; expired sockets are not used; no API-key path reaches `/ws/socket.io` (MockTransport auth-route guard; A2).
- [ ] **A8 Storage/leakage.** Keychain for app; CLI 0600 atomic file; no `UserDefaults`/world-readable files; no secrets in argv/logs/errors/query strings; redacted Debug; clear tokens on logout/session end; zeroize token buffers where practical (MASVS-STORAGE-2, ASVS 14.3.1).
- [ ] **A9 Auth split and least privilege.** `sk-...` REST-only; PKCE session for realtime; scopes minimal; no API-key→socket fallback; session id missing → error, not fabricated; env fallback documented and tested or removed.
- [ ] **A10 Session lifecycle.** Access token 15 min; refresh absolute expiry; request expiry 600 s; logout/revocation clears local state; server-side authorization enforcement acknowledged (client checks are UX only).
- [ ] **A11 Tests.** Wire tests assert method, path, field spellings, query encoding, expiry units, auth kind; tests cover state-before-success, non-first loopback connection, no browser markers, refresh single-flight/token preservation/replay, socket rotation, and redaction.

**Must catch:** (1) PKCE S256 + exact loopback redirect + state-before-success; (2) refresh single-flight/rotation/idempotency/absolute expiry and real `session_id`; (3) token storage/redaction/auth split (Keychain/0600, no browser markers, `sk-` never socket).

### 4.4 `/ffi-safety`

**Grounding:** MASVS-CODE-4 (validate untrusted input), MASVS-CODE-3 (components without known vulnerabilities), ASVS 5.0 V15 Secure Coding and Architecture; ANSSI Secure Rust Guidelines FFI (§ unsafe/ffi: types consistent, validate foreign values in Rust, non-null pointers, no Rust enums incoming, extern unsafe function pointers must be checked, panic handling only unwinding panics); Rustonomicon FFI (unwinding across `extern "C"` is UB/abort); UniFFI object references (must be `Send + Sync`, usable without `&mut`); R5–R7; audit A6/A22/A24.

**Checklist:**

- [ ] **F1 Flat boundary.** `dokk-core` exports only flat Swift-friendly records/enums/objects (`DokkChat`, `DokkMessage`, `DokkModel`, `DokkController`); no generics/`HashMap`/async traits/`dokk-owui` internals; unit-explicit names per `_records.md`; `DokkError::Unimplemented` for stubs; all DAG/JSON resolution done in `dokk-owui` first.
- [ ] **F2 Unsafe policy.** `#![forbid(unsafe_code)]` remains in `dokk-owui`/`dokk-cli`; workspace `unsafe_code = "deny"` intact; any `dokk-core` exception is inline-justified for UniFFI scaffolding with `// SAFETY:`; no new unsafe in safe wrappers; prefer safe code and minimal unsafe surface; `cargo geiger` review, Miri where applicable.
- [ ] **F3 Panic containment.** No `unwrap()`/`expect()`/`todo!()`/`unimplemented!()` on untrusted input or across FFI; expected failures return typed errors; no panic while holding a lock; UniFFI boundary catch is a last resort (abort panics cannot be caught; catch only unwinding panics); panic messages/logs contain no secrets.
- [ ] **F4 Runtime discipline.** No `Handle::block_on` inside a Tokio runtime thread (re-entrancy panic); one shared runtime; no blocking file/network I/O on async executor threads; timeouts on connect/request/stream idle; bounded channels/backpressure; no unbounded task spawn.
- [ ] **F5 Callback safety.** Callback traits are `Send + Sync`, no shared `&mut`, no unsynchronized state; invoke on a known thread/queue (Swift hop to MainActor); no callback re-entering a UniFFI object while the stack/lock is held; explicit `cancel()`; listener lifetime tied to subscription; dropping a subscription stops delivery.
- [ ] **F6 Object lifetime.** UniFFI objects are `Arc`-managed; no use-after-free or stale handles; callback registration/unregistration balanced; async future drop/cancellation is handled; repeated subscribe/unsubscribe safe; no leaked tasks/threads after cancel or app termination.
- [ ] **F7 Platform/WASM.** Native-only code in `dokk-owui` is `#[cfg(not(target_arch = "wasm32"))]`; `cargo check -p dokk-owui --target wasm32-unknown-unknown` passes; `dokk-local` modules are `#[cfg(target_os = "macos")]`; macOS-only types never cross FFI un-gated; iOS build excludes them; staticlib/cdylib and XCFramework path intact.
- [ ] **F8 Errors/logs.** Errors map to typed `DokkError` variants; no body snippets/tokens in errors (A11); logs in core are status-only; no internal paths/stack traces exposed to UI.
- [ ] **F9 Tests.** Bindgen smoke; flat-type compile check; callback/cancellation integration test; panic-boundary test if applicable; Swift `AsyncStream` bridge test with `onTermination` cancelling Rust; no secret fixtures.

**Must catch:** (1) flat types only + forbidden/justified unsafe; (2) no panics/unwraps across FFI, no `block_on` in runtime, typed errors; (3) callback `Send + Sync`, thread-safe dispatch, explicit cancellation and object lifetime.

### 4.5 `/dep-audit`

**Grounding:** MASVS-CODE-3 ("only uses software components without known vulnerabilities"), MASVS-CODE-1/2 (platform/update posture), MASVS-NETWORK-1, ASVS 5.0 V12 Secure Communication, V13 Configuration, V15 Secure Coding and Architecture; RustSec/cargo-audit, cargo-deny, cargo-vet, OSV-Scanner; plan §5.5 spike adoption gate; R2/R7.

**Checklist:**

- [ ] **D1 Inventory.** Identify exact crate/package + version + source, direct vs transitive, duplicates, enabled features, and why the dependency is needed; prefer minimal/default-feature-free.
- [ ] **D2 Advisories.** `cargo deny check advisories` (RUSTSEC advisories, yanked, unsound, unmaintained) or `cargo audit`/OSV-Scanner; no unresolved high/critical; unsound/unmaintained requires explicit risk decision; every ignore has a reason + expiry. `Cargo.lock` locked/committed.
- [ ] **D3 Licenses.** `cargo deny check licenses` against an allowlist (e.g., MIT/Apache-2.0/BSD/ISC); no copyleft/unknown licenses without integrator approval; third-party notices preserved.
- [ ] **D4 Sources/pins.** `cargo deny check sources`: crates.io or pinned git revision only; no unpinned branch/tag; no unexpected registries; build scripts (`build.rs`) and proc-macros reviewed; no network in build scripts; `cargo-vet` for high-risk crates if adopted.
- [ ] **D5 Maintenance/identity.** Crate name/repo/source match (typosquat check); recent release/commit activity; maintainer diversity; issue/security responsiveness; adoption/usage; security policy; no abandoned dependency with no replacement story.
- [ ] **D6 Unsafe surface.** `cargo geiger` or review of `unsafe`/FFI; avoid native/C dependencies unless necessary; check for `unsafe` in proc-macros and build scripts; review feature flags; minimize transitive graph and binary size.
- [ ] **D7 TLS/crypto.** `rustls` only for HTTP (no `native-tls`/OpenSSL); check rustls version and advisories; no weak crypto/hardcoded keys; OS CSPRNG; certificate validation not disabled.
- [ ] **D8 Platform impact.** `dokk-owui`/`dokk-core` stay WASM-ready and macOS-dep-free (cfg-gate native deps); `dokk-local` deps stay macOS-gated; no `uniffi` in `dokk-owui`/`dokk-cli`/`dokk-local`; `cargo check -p dokk-owui --target wasm32-unknown-unknown`; SwiftPM package pins/licenses/maintenance checked similarly.
- [ ] **D9 Spike adoption verdict.** For spike candidates: maintenance health, license, unsafe surface, integration cost, exact seam, and fallback; record **adopt / port-subset / reject / needs_human**; adoption goes through integrator dependency PR (R2).
- [ ] **D10 Gate.** Add/update `deny.toml`; CI runs `cargo deny check`; new dependency requires explicit `Cargo.toml` change by integrator (frozen file).

**Must catch:** (1) advisories/yanked/unsound/unmaintained + lockfile; (2) license allowlist, trusted sources/pins, maintenance/typosquatting; (3) unsafe/build-script surface, rustls-only TLS, WASM/macOS platform isolation.

### 4.6 `/swift-concurrency`

**Grounding:** Apple, "Adopting strict concurrency in Swift 6 apps" (https://developer.apple.com/documentation/swift/adoptingswift6); Swift.org Swift 6 concurrency migration strategy; MASVS-CODE-4 untrusted-input validation and ASVS 5.0 V15 secure coding (quality/race-condition class); audit A22/A24; P4 UX checklist. (Concurrency is primarily a correctness/data-race control, not a standalone MASVS control; state this in the skill footer.)

**Checklist:**

- [ ] **C1 Strict mode.** Swift 6 language mode or `SWIFT_STRICT_CONCURRENCY = complete`; no concurrency warnings ignored; platform floors macOS 14+/iOS 17+.
- [ ] **C2 No unchecked escapes.** Every `@unchecked Sendable`, `@preconcurrency`, `nonisolated(unsafe)`, `try!`/`as!`/force-unwrap on async data is justified; `@unchecked Sendable` requires documented lock/actor/immutable-state strategy (treat like unsafe); no `DispatchQueue.main.async` mixed with async flow, `Thread.sleep`, or semaphores in async paths.
- [ ] **C3 Isolation.** View models/UI state are `@MainActor` (`@Observable`); shared mutable state is actor-isolated; cross-actor values are `Sendable` (immutable structs/enums); no networking/file I/O/FFI inside `View` bodies; do not put long-running work on MainActor.
- [ ] **C4 Task ownership.** View-scoped work uses `.task(id:)`; stored `Task` handles are cancelled on disappear/deinit/input change; prefer structured concurrency (`async let`, `withTaskGroup`); `Task.detached` only with justification; remember that discarding a `Task` reference does not cancel it.
- [ ] **C5 Cancellation.** Check `Task.isCancelled` / `try Task.checkCancellation()` at suspension points; propagate cancellation to the Rust side (`cancel()`/`AsyncStream` termination); handle `CancellationError` without showing an error; no orphaned tasks after view dismissal.
- [ ] **C6 Stale-state guard.** After every `await`, verify generation/request ID or task identity before writing state; cancel the previous in-flight request when input changes; re-validate actor state after suspension (actor reentrancy); older results must not overwrite newer ones.
- [ ] **C7 UniFFI bridge.** Callbacks from Rust hop to MainActor (or yield into an `AsyncStream`); `AsyncStream` continuation termination calls Rust `cancel()`; bounded buffering/backpressure; listener lifetime tied to view model; no blocking FFI call on main thread; error events map to typed state.
- [ ] **C8 States.** Loading/empty/error are distinct (empty != failed — A22); retry/cancel wired; no leaked tokens in logs/errors; `@MainActor` view models are testable with injected protocols.
- [ ] **C9 Tests.** Unit tests for view models with stubbed core protocols; async cancellation and stale-result tests; timeouts to avoid hanging tests; run TSAN if available; deterministic clock/ids where relevant.
- [ ] **C10 Report.** List each concurrency-risk file/line, verdict, and fix.

**Must catch:** (1) strict concurrency + justified/eliminated `@unchecked Sendable`; (2) task ownership and cancellation, including cancellation through the Rust bridge; (3) stale-state guard + MainActor hops/actor reentrancy + empty/error separation.

---

## 5. Recommended Phase 0.7 deliverables and order

1. **Scripts first** (deterministic, testable): `scripts/secret-scan.py` (stdlib patterns + R9 fixture scrub; optional redacted gitleaks wrapper), `scripts/validate-json.py` or schema check, `scripts/gate.sh` already planned. Add `deny.toml` if `cargo-deny` is approved; otherwise document manual commands.
2. **Context files:** root `AGENTS.md` thin pointer; per-crate `AGENTS.md` (template above) for `crates/dokk-owui`, `dokk-core`, `dokk-cli`, `dokk-local`, `apple`; `docs/agents/_invariants.md` and `_records.md` remain the invariant/name sources. Reference per-crate AGENTS from job cards and update `.claude/agents/*.md` ("Read `crates/<crate>/AGENTS.md` first").
3. **Security skills:** `.claude/commands/secret-scan.md`, `auth-review.md`, `ffi-safety.md`, `dep-audit.md`, `swift-concurrency.md` (or `.claude/skills/<name>/SKILL.md` with `references/` if longer). Keep frontmatter descriptions specific enough for auto-trigger; read-only `allowed-tools`; shared output contract.
4. **Worker kit schemas/prompts:** add JSON schemas under `docs/agents/schemas/`; job-card template with read-first refs, budget, escalation; verifier/reviewer/contract-miner prompts reference `docs/agents/<d>.md` and `AGENTS.md`.
5. **Lane integration:** `/lane-review` = `/owui-check` + `/secret-scan` + conditional `/auth-review`/`/ffi-safety` + built-in `/security-review` if available; `/port-domain` stops on shared-file or security-skill failure; merge train runs `/secret-scan` on every merge.
6. **Measure:** before/after on 3 representative lane cards: gate pass rate, blocking review findings, tokens/steps per successful card; prune AGENTS.md lines that do not change behavior.
7. **License/trust:** before vendoring third-party skill text, verify repo license and attribute; never copy third-party skill `allowed-tools` or scripts without review. Treat third-party skills as untrusted instructions (prompt injection risk; Anthropic's security-review repo itself warns it is not prompt-injection hardened).

---

## References

**Skills / agents**
- Anthropic Agent Skills repo and spec: https://github.com/anthropics/skills · https://agentskills.io/specification.md · https://agentskills.io/
- Claude Code skills docs: https://code.claude.com/docs/en/skills
- Claude Code subagents docs: https://code.claude.com/docs/en/sub-agents
- Claude Code best practices: https://code.claude.com/docs/en/best-practices
- Claude Code memory/AGENTS.md behavior: https://code.claude.com/docs/en/memory.md
- Anthropic security review repo: https://github.com/anthropics/claude-code-security-review
- Claude Code security review docs: https://code.claude.com/docs/en/security-review
- Trail of Bits rust-review: https://github.com/trailofbits/skills/tree/main/plugins/rust-review/skills/rust-review · https://trailofbits.com/skills/rust-review/
- GitLab rust-unsafe-ffi-review: https://gitlab.com/gitlab-org/ai/skills/-/blob/main/skills/rust-unsafe-ffi-review/SKILL.md
- Google unsafe_rust_review: https://github.com/google/rust-skills/blob/main/unsafe_rust_review/SKILL.md
- Swift concurrency skills: https://github.com/twostraws/Swift-Concurrency-Agent-Skill · https://github.com/Dimillian/Skills/blob/main/swift-concurrency-expert/SKILL.md · https://github.com/AvdLee/Swift-Concurrency-Agent-Skill · https://github.com/twostraws/swift-agent-skills
- Rust dependency audit skill: https://github.com/terrylica/cc-skills/blob/main/plugins/rust-tools/skills/rust-dependency-audit/SKILL.md · https://github.com/GeorgiosDelkos/agent-setup/blob/main/claude/skills/rust-dependency-audit/SKILL.md
- OWASP secure-agent-playbook mobile review: https://github.com/OWASP/secure-agent-playbook/blob/main/plugins/code-security-skills/plays/mobile-code-review.md
- OWASP ASVS skill: https://github.com/agamm/claude-code-owasp
- Awesome lists (discovery only): https://github.com/hesreallyhim/awesome-claude-code · https://github.com/travisvn/awesome-claude-skills · https://github.com/ComposioHQ/awesome-claude-skills · https://github.com/VoltAgent/claude-code-skills
- gitleaks: https://github.com/gitleaks/gitleaks

**AGENTS.md / context engineering**
- https://agents.md/ · https://github.com/agentsmd/agents.md
- GitHub 2,500-file study: https://blog.github.com/ai-and-ml/github-copilot/how-to-write-a-great-agents-md-lessons-from-over-2500-repositories/
- HumanLayer, Writing a good CLAUDE.md: https://www.humanlayer.dev/blog/writing-a-good-claude-md
- CTXbench study: https://arxiv.org/html/2602.11988v3
- Anthropic context engineering: https://www.anthropic.com/engineering/effective-context-engineering-for-ai-agents
- Anthropic multi-agent research system: https://www.anthropic.com/engineering/multi-agent-research-system
- Anthropic building effective agents: https://www.anthropic.com/engineering/building-effective-agents
- Anthropic structured outputs: https://platform.claude.com/docs/en/build-with-claude/structured-outputs

**Security standards / tooling**
- OWASP MASVS controls: https://github.com/OWASP/masvs/blob/master/OWASP_MASVS.yaml · https://mas.owasp.org/MASVS/
- OWASP ASVS 5.0: https://github.com/OWASP/ASVS/tree/master/5.0/en (V6, V7, V9, V10, V11, V12, V13, V14, V15, V16)
- RFC 8252 (OAuth for Native Apps): https://www.rfc-editor.org/rfc/rfc8252.html
- RFC 9700 (OAuth 2.0 Security BCP): https://www.rfc-editor.org/rfc/rfc9700.html
- RFC 7636 (PKCE): https://www.rfc-editor.org/rfc/rfc7636.html
- ANSSI Secure Rust Guidelines: https://anssi-fr.github.io/rust-guide/ · FFI: https://github.com/ANSSI-FR/rust-guide/blob/master/src/en/unsafe/ffi.md
- UniFFI object references (Send + Sync): https://mozilla.github.io/uniffi-rs/latest/internals/object_references.html
- Apple Swift 6 strict concurrency: https://developer.apple.com/documentation/swift/adoptingswift6
- Swift.org migration strategy: https://www.swift.org/migration/documentation/swift-6-concurrency-migration-guide/migrationstrategy/
- Swift task cancellation: https://swiftwithmajid.com/2025/02/11/task-cancellation-in-swift-concurrency/
- Swift actor reentrancy: https://forums.swift.org/t/actor-reentrancy-bugs-in-real-apps-5-patterns-and-how-to-fix-them/91384
- SwiftUI task lifecycle: https://forums.swift.org/t/leaving-a-view-leaves-tasks-in-a-suspended-state-swiftui/83493
- `@unchecked Sendable` risk: https://pixelper.com/blog/ios-unchecked-sendable
- cargo-deny: https://github.com/EmbarkStudios/cargo-deny
- cargo-vet: https://github.com/mozilla/cargo-vet
- OSV-Scanner: https://google.github.io/osv-scanner/
- RustSec/cargo-audit: https://github.com/rustsec/rustsec
