export const meta = {
  name: 'dokk-wave-runner',
  description: 'Journal-idempotent wave lanes: impl → deterministic gate bundle → judgment-only J6 verify → J7 review',
  phases: [
    { title: 'Resume', detail: 'read durable wave journal + branch heads (restart-safe)' },
    { title: 'Implement', detail: 'worktree-isolated lanes from pre-cut packs + slices' },
    { title: 'Gates', detail: 'deterministic script bundle per lane head' },
    { title: 'Verify', detail: 'J6 judgment on what gates cannot encode' },
    { title: 'Review', detail: 'J7 judgment-only lane review' },
  ],
}

// args = {
//   wave: '2a-1',
//   domains: [{ key, slug, layer: 'client'|'ffi'|'cli'|'ui', model, effort, agentType,
//               ownership: ['knowledge'], allow: ['<lowercase globs>'],
//               job: '<short lane brief>' }],
//   maxFixRounds: 1,
// }
// allow MUST enumerate every NEW file the pack lets the lane create (the
// ownership gate checks creations too, not just edits — 1.4/1.5c false-fails
// came from allow-sets missing lane-declared additions). Quote patterns in
// the gate prompt; zsh glob-expands unquoted ones.
// Pre-reqs (integrator, before launch): precut-research merged (packs + slices),
// disk budget checked, root checkout on main. Launch: Workflow({scriptPath:
// 'scripts/workflows/wave-runner.js', args}). On session restart: relaunch the
// SAME script + args — the Resume scout skips journal-recorded stages.
// On resumeFromRunId AFTER the journal changed (integrator put/invalidate):
// pass a fresh args.resumeNonce — the harness caches the scout's ORIGINAL
// (stale) journal read otherwise, and recorded stages re-run.
// Merges are NOT done here; integrator runs /merge-train from the journal.

const A = typeof args === 'string' ? JSON.parse(args) : (args || {})
const wave = A.wave
const lanes = A.domains
if (!wave || !Array.isArray(lanes) || !lanes.length) {
  throw new Error('wave-runner args must be {wave, domains:[{key,slug,layer,model,effort,agentType,ownership,job}]}')
}
const maxFixRounds = A.maxFixRounds || 1
const ROOT = '/Users/pranav/Developer/dokk_app'

const RESUME_SCHEMA = {
  type: 'object', required: ['journal', 'heads'],
  properties: {
    journal: { type: 'object' },  // key → recorded data object
    heads: { type: 'object' },    // branch → full sha (empty string if branch absent)
  },
}
const IMPL_SCHEMA = {
  type: 'object', required: ['branch', 'worktree', 'commits', 'gates', 'summary'],
  properties: {
    branch: { type: 'string' }, worktree: { type: 'string' },
    commits: { type: 'array', items: { type: 'string' } },  // FULL shas, oldest→newest
    gates: { type: 'object' },
    escalations: { type: 'array', items: { type: 'string' } },
    findings: { type: 'array', items: { type: 'string' } },
    summary: { type: 'string' },
  },
}
const GATES_SCHEMA = {
  type: 'object', required: ['sha', 'all_green', 'results'],
  properties: {
    sha: { type: 'string' }, all_green: { type: 'boolean' },
    results: { type: 'array', items: { type: 'object', required: ['gate', 'status'],
      properties: { gate: { type: 'string' }, status: { enum: ['pass', 'fail', 'skip'] },
                    tail: { type: 'string' } } } },  // tail ≤ 15 lines per gate
  },
}
const VERIFY_SCHEMA = {
  type: 'object', required: ['verdict', 'mismatches'],
  properties: {
    verdict: { enum: ['pass', 'fail'] },
    mismatches: { type: 'array', items: { type: 'object', required: ['file', 'issue'],
      properties: { file: { type: 'string' }, issue: { type: 'string' }, vendor_evidence: { type: 'string' } } } },
    notes: { type: 'string' },
  },
}
const REVIEW_SCHEMA = {
  type: 'object', required: ['verdict', 'findings'],
  properties: {
    verdict: { enum: ['APPROVE', 'REQUEST_CHANGES'] },
    findings: { type: 'array', items: { type: 'string' } },
    notes: { type: 'string' },
  },
}

const WORKTREE_RULES = `GIT DISCIPLINE: you are in a fresh isolated worktree. pwd at start; cd back to it in EVERY Bash call; every Read/Edit/Write path lives under it. NEVER touch ${ROOT} root checkout. First: git submodule update --init --depth 1. Rename your auto-created branch: git branch -m feat/<slug>. Read before Write/Edit (harness precondition). Builds through scripts/gate.sh; source "$HOME/.cargo/env" in every shell. Checkpoint atomic Conventional Commits only after gates green. No merge, no push.`

const FIX_RULES = wt => `The lane worktree ALREADY EXISTS at ${wt}. cd there in EVERY Bash call; every Read/Edit/Write path must be under ${wt}. Never create a worktree or branch, never touch ${ROOT} root. source "$HOME/.cargo/env"; builds through scripts/gate.sh.`

const JOURNAL_PUT = (key) => `Before your final structured output, record it durably: write the SAME JSON you will return to a temp file under your worktree (or /tmp), then run: python3 ${ROOT}/scripts/wave-journal.py put ${wave} '${key}' --file <path>. (Restart idempotency — the next run skips recorded stages.)`

log(`wave ${wave}: ${lanes.length} lane(s) — journal-idempotent pipeline`)

// ── Resume scout: one cheap agent reads the durable journal (survives restarts) ──
const resume = await agent(`Resume scout for Dokk wave ${wave} (nonce ${A.resumeNonce || 'initial'}). In ${ROOT} run exactly:
1. python3 scripts/wave-journal.py list ${wave}   (may print nothing — fine)
2. For EVERY listed key: python3 scripts/wave-journal.py get ${wave} '<key>'
3. For every branch named in any impl record (and these lane branches: ${lanes.map(l => 'feat/' + l.slug).join(', ')}): git rev-parse --verify <branch> 2>/dev/null || echo absent
Return {journal: {<key>: <parsed get output>}, heads: {<branch>: <sha or "">}}. No other work, no edits.`,
  { label: 'resume-scout', phase: 'Resume', schema: RESUME_SCHEMA, model: 'haiku', effort: 'low' })
const journal = (resume && resume.journal) || {}
const heads = (resume && resume.heads) || {}
const cached = k => (Object.prototype.hasOwnProperty.call(journal, k) ? journal[k] : null)
for (const k of Object.keys(journal)) log(`resume: journal hit ${k}`)

const gateBundlePrompt = (l, impl, head) => `Deterministic gate runner for Dokk lane ${l.key} (wave ${wave}). ${FIX_RULES(impl.worktree)}
Run each gate; capture exit status and the LAST 15 lines of output (never the full log):
1. scripts/gate.sh make check
2. python3 scripts/check-frozen-files.py --base main --domain ${l.ownership.join(' ')}${(l.allow || []).length ? ' --allow ' + l.allow.map(p => `'${p}'`).join(' ') : ''}   (keep the quotes — zsh glob-expands unquoted patterns)
3. scripts/gate.sh cargo check -p dokk-client --target wasm32-unknown-unknown   (client/ffi lanes only)
${l.layer === 'ffi' ? '4. scripts/gate.sh make ffi   (bindgen smoke)\n5. cd apple && swift build && swift test\n' : ''}${l.layer === 'ui' ? '4. swift build && swift test (in apple/) + ./scripts/swift-lint.sh\n' : ''}sha = git rev-parse HEAD (report the ACTUAL sha even if it differs from ${head}).
all_green = every applicable gate passed. Record with the key '${l.key}:gates:<sha>' REPLACING <sha> with the actual sha you measured: python3 ${ROOT}/scripts/wave-journal.py put ${wave} '<key>' --file <json>. Return structured output.`

const results = await pipeline(
  lanes,
  // ── Implement (skip on journal hit) ──
  async l => {
    const hit = cached(`${l.key}:impl`)
    if (hit && hit.branch) {
      log(`${l.key}: impl cached (${hit.branch}) — skipping`)
      return { impl: hit, head: heads[hit.branch] || (hit.commits || []).slice(-1)[0] }
    }
    const impl = await agent(`You are a Dokk port lane worker (lane ${l.key}, wave ${wave}). Read FIRST: docs/agents/_invariants.md, your crate's AGENTS.md, .claude/commands/port-domain.md, and your pre-cut pack docs/agents/${l.key}.md — the pack lists your contract slices, exemplars, owned files, and traps. Context is pulled, not pushed — no repo tours.
${WORKTREE_RULES}
Your lane: ${l.job}
R1 owned files only; frozen files → STOP and escalate. R3 contract-first (slice exists; cite vendor file:line for anything you add). R4 wire-shape test per endpoint. R6 NotImplemented stubs. R7 wasm cfg. R9 zero secrets. Lean comments (why over what; new files ≤0.30 comment ratio — scripts/check-comment-density.py gates it).
When done return: branch feat/${l.slug}, worktree absolute path, FULL commit shas oldest→newest, gate results, escalations, findings, one-paragraph summary. ${JOURNAL_PUT(`${l.key}:impl`)}`,
      { label: `impl:${l.key}`, phase: 'Implement', schema: IMPL_SCHEMA, model: l.model, effort: l.effort, isolation: 'worktree', agentType: l.agentType })
    if (!impl) return null
    return { impl, head: (impl.commits || []).slice(-1)[0] }
  },
  // ── Deterministic gates front-run all LLM judgment ──
  async (r, l) => {
    if (!r) return null
    let { impl, head } = r
    let g = cached(`${l.key}:gates:${head}`)
    if (!g) {
      g = await agent(gateBundlePrompt(l, impl, head),
        { label: `gates:${l.key}`, phase: 'Gates', schema: GATES_SCHEMA, model: 'haiku', effort: 'low' })
    } else log(`${l.key}: gates cached @${head.slice(0, 8)}`)
    if (g && g.sha && g.sha !== head) head = g.sha  // trust the measured head
    let rounds = 0
    while (g && !g.all_green && rounds < maxFixRounds) {
      rounds++
      log(`${l.key}: gate failure — fix round ${rounds}`)
      const failed = (g.results || g.gates || []).filter(x => x.status === 'fail')
      const fix = await agent(`You are taking over Dokk lane ${l.key} for ONE fix round (wave ${wave}). ${FIX_RULES(impl.worktree)}
These deterministic gates failed:\n${JSON.stringify(failed, null, 1)}\nFix each at the root (code AND contract slice if the contract is wrong — P6). Re-run the failing gates until green, commit atomically. Return the impl structure with updated FULL commits/gates. ${JOURNAL_PUT(`${l.key}:impl`)}`,
        { label: `fix:${l.key}`, phase: 'Gates', schema: IMPL_SCHEMA, model: l.model, effort: l.effort, agentType: l.agentType })
      if (!fix) break
      impl = fix
      head = (fix.commits || []).slice(-1)[0]
      g = await agent(gateBundlePrompt(l, impl, head),
        { label: `regates:${l.key}`, phase: 'Gates', schema: GATES_SCHEMA, model: 'haiku', effort: 'low' })
    }
    return { impl, head, gates: g }
  },
  // ── J6: judgment-only wire verification (gates already decided the rest) ──
  async (r, l) => {
    if (!r) return null
    let { impl, head, gates } = r
    if (!gates || !gates.all_green) return { ...r, verify: null, blocked: 'gates' }
    const vkey = `${l.key}:verify:${head}`
    let v = cached(vkey)
    if (v) log(`${l.key}: verify cached @${head.slice(0, 8)}`)
    const verifyPrompt = `You are an adversarial wire-shape verifier (J6) for Dokk lane ${l.key} (wave ${wave}). READ-ONLY. In ${ROOT}: git diff main..${impl.branch} — NEVER git checkout the lane branch (a worktree holds it); read lane files under ${impl.worktree} or via git show ${impl.branch}:<path>. Vendor submodule is initialized in the root checkout.
The deterministic gate bundle ALREADY passed (do not re-run these checks): ${JSON.stringify((gates.results || gates.gates || []).map(x => ({ gate: x.gate, status: x.status })))}
Your judgment is ONLY what scripts cannot encode: serde structs vs vendor/open-webui pydantic semantics — OR-shaped outputs, optional vs nullable, defaults, unit conversions (chat ms / message s), camelCase DAG keys, AuthKind routing, x-needs-human items in the contract slices listed in docs/agents/${l.key}.md. For FFI/streaming lanes also: callback thread-safety (off-lock/off-main), flat-type discipline, sid-vs-session-id intent, cancellation. Try to REFUTE; a mismatch you cannot support with vendor file:line evidence is not a finding. For large contract files use jq, never Read the aggregate openapi-subset.json whole.
Return verdict pass/fail + mismatches[] (file, issue, vendor_evidence). ${JOURNAL_PUT(vkey)}`
    if (!v) v = await agent(verifyPrompt, { label: `verify:${l.key}`, phase: 'Verify', schema: VERIFY_SCHEMA, model: 'sonnet', effort: 'low' })
    let rounds = 0
    while (v && v.verdict === 'fail' && v.mismatches.length && rounds < maxFixRounds) {
      rounds++
      log(`${l.key}: J6 refuted ${v.mismatches.length} shape(s) — fix round ${rounds}`)
      const fix = await agent(`You are taking over Dokk lane ${l.key} for ONE fix round (wave ${wave}). ${FIX_RULES(impl.worktree)}
The wire verifier refuted these shapes:\n${JSON.stringify(v.mismatches, null, 1)}\nFix each at the root (code AND contract slice if the contract itself is wrong — P6), re-run gates, commit atomically. Return the impl structure with updated FULL commits/gates. ${JOURNAL_PUT(`${l.key}:impl`)}`,
        { label: `fix:${l.key}`, phase: 'Verify', schema: IMPL_SCHEMA, model: l.model, effort: l.effort, agentType: l.agentType })
      if (!fix) break
      impl = fix
      head = (fix.commits || []).slice(-1)[0]
      gates = await agent(gateBundlePrompt(l, impl, head),
        { label: `regates:${l.key}`, phase: 'Verify', schema: GATES_SCHEMA, model: 'haiku', effort: 'low' })
      if (!gates || !gates.all_green) return { impl, head, gates, verify: null, blocked: 'gates-after-fix' }
      v = await agent(verifyPrompt + `\nRE-verification after a fix round; branch head moved to ${head}.`,
        { label: `reverify:${l.key}`, phase: 'Verify', schema: VERIFY_SCHEMA, model: 'sonnet', effort: 'low' })
    }
    return { impl, head, gates, verify: v }
  },
  // ── J7: judgment-only review; receives the whole evidence bundle ──
  async (r, l) => {
    if (!r) return null
    if (r.blocked) return { lane: l.key, ...r, review: null }
    const { impl, head, gates, verify } = r
    const rkey = `${l.key}:review:${head}`
    let review = cached(rkey)
    if (review) log(`${l.key}: review cached @${head.slice(0, 8)}`)
    else {
      review = await agent(`Merge-train lane review (J7) for Dokk lane ${l.key} (wave ${wave}). Apply .claude/commands/lane-review.md — JUDGMENT ONLY. In ${ROOT}: git diff main..${impl.branch}; NEVER checkout the lane branch (worktree holds it); lane files at ${impl.worktree}.
Evidence bundle (gates already decided these — never re-judge by eye):
- Deterministic gates: ${JSON.stringify((gates.results || gates.gates || []).map(x => ({ gate: x.gate, status: x.status })))}
- J6 wire verdict: ${verify ? verify.verdict : 'unavailable'}${verify && verify.mismatches.length ? ' (' + verify.mismatches.length + ' mismatches)' : ''}
- Lane summary: ${impl.summary}
- Escalations: ${JSON.stringify(impl.escalations || [])}
Judge only: five OWUI contract rules semantics, R-invariant intent, P4 UX bar (UI lanes), security checklist items scripts cannot encode, comment clarity. Use jq for contract slices; never Read files >256KB whole. Output APPROVE or REQUEST_CHANGES with numbered findings citing file:line. ${JOURNAL_PUT(rkey)}`,
        { label: `review:${l.key}`, phase: 'Review', schema: REVIEW_SCHEMA, model: 'sonnet', effort: 'low', agentType: 'reviewer' })
    }
    return { lane: l.key, branch: impl.branch, worktree: impl.worktree, head, commits: impl.commits,
             gates, escalations: impl.escalations || [], verify, review }
  },
)

const done = results.filter(Boolean)
log(`wave ${wave}: ${done.length}/${lanes.length} lanes through the pipeline — integrator merge train next (/merge-train reads the journal)`)
return { wave, lanes: done }
