# Legal — open-source license and notice obligations

Status: revised 2026-12-24 by operator directive (Dokk is open source under
MIT). Supersedes the 2026-12-23 personal-use declaration and its 50-user
gate. Engineering record, not legal advice.

## Vendored agent skills

`.agents/skills/svelte-core-bestpractices` and `.agents/skills/svelte-code-writer` are copied from `sveltejs/ai-tools` under MIT. Each skill directory keeps the upstream LICENSE.

## Dokk license

Dokk is **open source under the MIT license** (`LICENSE` at repo root,
copyright 2026 Pranav Suri). The former personal-use / ≤50-user product
constraint is removed.

## Open WebUI material

Vendor pin: `vendor/open-webui` @ `dd63cdd5ee1124ca10ac73bdea8fae7744dc5be5`
(v0.14.3). `vendor/` is never modified and never shipped as the Dokk server.
Copying OWUI material into Dokk trees where it saves time is authorized by
the operator (2026-12-24); the server core is a Rust rewrite regardless.

OWUI license terms (`vendor/open-webui/LICENSE`, "Open WebUI License"):

- **Clauses 1–3 (BSD-style notice)** apply to any covered material copied
  into Dokk: source redistributions retain the copyright notice, conditions,
  and disclaimer; binaries reproduce them in accompanying materials; no
  endorsement using contributor names. Record copies in
  `docs/legal-notices.md` (created when the first covered copy lands).
- **Clause 4 (branding)**: removing "Open WebUI" branding beyond 50 end
  users in a rolling 30-day window requires permission or an enterprise
  license. **Operator owns this risk** (2026-12-24 directive: "if it gets
  to it I'll get an enterprise license"). Not an engineering gate; does not
  block releases.
- `LICENSE_HISTORY`: pre-`60d84a3` three-clause BSD (Timothy Jaeryang Baek),
  pre-`a76068d` MIT. Record which terms apply to copied material by its
  origin commit.

## T3 Code (architecture + UI inspiration)

T3 Code (`github.com/pingdotgg/t3code`, MIT, copyright T3 Tools Inc) was
studied for control-plane architecture and sidebar/UI patterns; see
`docs/plans/t3-code-port-map.md`. No T3 source has been copied into Dokk — the
ACP connector (`crates/dokk-server/src/acp/`) and the sidebar are
re-implementations in Rust/Svelte. Named Dokk themes `forge` and `plum` remap
public T3 Code / T3 Chat dark palette roles onto Dokk token keys; they do not
copy T3 CSS, theme files, or branding. If a future change reuses T3 code or
substantial snippets, copy the MIT copyright + permission notice into
`docs/legal-notices.md` and the copied file, and never use the T3 name/logo to
imply affiliation.

## Notice practice (cheap, durable)

- Retain OWUI / historical copyright notices in `docs/legal-notices.md` for
  covered source copied into Dokk trees or shipped in binaries.
- Map ported or rewritten modules to vendor `file:line` (`x-source`
  discipline), including behavior reimplemented in Rust.
- Do not use Open WebUI contributor names to endorse Dokk.

## Other open-source inputs

- oikb (`https://github.com/open-webui/oikb`): external knowledge-base sync
  companion the server speaks to over HTTP. Record its license in
  `docs/legal-notices.md` when vendored, packaged, or shipped.
- Supabase (Apache-2.0): optional managed Postgres provider, not vendored
  code; its terms apply to the hosted service only.
- Mac Ollama, Tailscale, model-provider APIs: separate services with their
  own terms; not relicensed by this file.

## Bits UI

- **bits-ui** (`web` dependency): MIT, copyright Hunter Johnston. Headless primitives for dialog, select, tabs, and menus. Dokk keeps its own token styling.

## Bundled icons (Lucide)

- **Lucide** (`design/icons/lucide/`, catalog `design/icons/catalog.json`):
  ISC, copyright Lucide Icons and Contributors. Feather-derived glyphs also
  carry the Cole Bemis MIT notice. Full text in `design/icons/LICENSE.lucide`.
  Web and Apple render the same vendored SVGs through `scripts/gen-icons.py`.

## Bundled fonts (OFL)

- **Inter Variable** (`design/fonts/Inter-Variable.ttf`): SIL OFL 1.1,
  copyright The Inter Project Authors. Copied from `vendor/open-webui`
  distribution. Inter is the web/UI system font stack.
- **JetBrains Mono** (`design/fonts/JetBrainsMono-{Regular,Bold}.ttf`):
  SIL OFL 1.1, copyright JetBrains s.r.o. Bundled for code rendering on all
  platforms — SF Mono cannot be redistributed. Downloaded from the official
  GitHub repository (`github.com/JetBrains/JetBrainsMono`).
- Full license details in `design/fonts/OFL.txt`. OFL permits bundling,
  embedding, and redistribution with free and commercial software.
