export const meta = {
  name: 'dokk-precut-research',
  description: 'Head-start J9 context packs + J1 contract mining for a wave (read-only vendor research, file outputs, no git)',
  phases: [
    { title: 'Brief', detail: 'J9: docs/agents/<domain>.md pack per domain' },
    { title: 'Mine', detail: 'J1: docs/api/domains/<domain>.json slice with vendor citations' },
  ],
}

// args = { wave: '2a-1', domains: ['knowledge', 'prompts', ...] }
// Integrator pre-creates branch chore/precut-<wave> in the ROOT checkout with
// vendor initialized; agents write disjoint files there and run NO git ops.
// After the run: integrator reviews the diff, runs make contract + gates,
// commits, and ff-merges BEFORE launching the wave runner.
const A = typeof args === 'string' ? JSON.parse(args) : (args || {})
const wave = A.wave
const domains = A.domains
if (!wave || !Array.isArray(domains) || !domains.length) {
  throw new Error('precut-research args must be {wave, domains:[...]}')
}

const PACK_SCHEMA = {
  type: 'object', required: ['domain', 'pack_path', 'endpoints', 'notes'],
  properties: {
    domain: { type: 'string' }, pack_path: { type: 'string' },
    endpoints: { type: 'integer' },
    notes: { type: 'array', items: { type: 'string' } },
  },
}
const MINE_SCHEMA = {
  type: 'object', required: ['domain', 'slice_path', 'citation_gate', 'needs_human'],
  properties: {
    domain: { type: 'string' }, slice_path: { type: 'string' },
    citation_gate: { enum: ['pass', 'fail', 'skipped-existing'] },
    needs_human: { type: 'array', items: { type: 'string' } },
  },
}

log(`precut ${wave}: ${domains.length} domain(s) — packs + slices, T3 fast workers`)

const results = await pipeline(
  domains,
  d => agent(`You are a Dokk context-briefer (J9) for domain "${d}" (wave ${wave}). Work in /Users/pranav/Developer/dokk_app (root checkout; vendor submodule is initialized). NO git operations, no builds. Write exactly one file: docs/agents/${d}.md (30-60 lines, lean — why over what).
Read: vendor/open-webui/backend/open_webui/routers/${d}.py and models/${d}.py (the ground truth), docs/api/domains/${d}.json if it exists, docs/agents/_invariants.md, and one exemplar pack if present (docs/agents/chats.md or similar).
Pack contents: endpoint list (method + path + one-line purpose), vendor file pointers, unit/casing gotchas (timestamp units, camelCase keys, OR-shaped outputs), exemplar code paths in crates/dokk-client/src/resources/, UI scope note (read-only vs editable per plan wave table), and known traps. Precision context so a lane worker never tours the repo.
Return structured output.`,
    { label: `pack:${d}`, phase: 'Brief', schema: PACK_SCHEMA, model: 'haiku', effort: 'low' }),
  async (pack, d) => {
    const mine = await agent(`You are a Dokk contract-miner (J1) for domain "${d}" (wave ${wave}). Work in /Users/pranav/Developer/dokk_app (root checkout; vendor initialized). NO git operations, no builds. Follow .claude/commands/contract-slice.md exactly.
If docs/api/domains/${d}.json already exists and covers the router, set citation_gate='skipped-existing' and only report gaps in needs_human — do not rewrite it.
Otherwise mine vendor/open-webui/backend/open_webui/routers/${d}.py (+ models/${d}.py) into docs/api/domains/${d}.json, copying the structure/style of docs/api/domains/chats.json. Every endpoint and field cites x-source "vendor/open-webui@dd63cdd5 backend/open_webui/...:NNN-MM (func_name)". Ambiguous pydantic → x-needs-human, never guess.
Validate before returning: python3 scripts/check-citations.py --domains ${d} (must print OK; fix citations until it does) and python3 -c "import json; json.load(open('docs/api/domains/${d}.json'))". Do NOT run make contract (integrator regenerates the aggregate on main).
Context pack just written: docs/agents/${d}.md. Return structured output.`,
      { label: `mine:${d}`, phase: 'Mine', schema: MINE_SCHEMA, model: 'haiku', effort: 'low' })
    return { domain: d, pack, mine }
  },
)

const ok = results.filter(Boolean)
const needsHuman = ok.flatMap(r => (r.mine && r.mine.needs_human) || [])
log(`precut ${wave}: ${ok.length}/${domains.length} domains done; ${needsHuman.length} needs-human item(s)`)
return { wave, domains: ok, needs_human: needsHuman }
