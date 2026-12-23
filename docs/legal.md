# Legal — personal-use declaration and notice obligations

Status: recorded 2026-12-23 for the owned-stack rewrite. This is an
engineering record, not legal advice.

## Personal-use declaration

Dokk is a **personal research / household** product.

- Operator: Pranav Suri
- Intended users: the operator, and at most a household
- End-user cap assumed: **≤ 50 natural persons with direct access in any
  rolling 30-day period**, permanently satisfied under current intent
- Live headcount at inventory (2026-12-23): **1** user row
  (`docs/infra-inventory.md`)

The operator stated on 2026-12-23 that this is a personal research project,
that copying from open-source repositories (including Open WebUI) is
acceptable for that use, and that licensing should not block the rewrite.
This file still records the Open WebUI license text that applies to
`vendor/open-webui` and to any copied or rewritten material, so the
assumption stays explicit.

## Open WebUI license (v0.14.3 tree)

Vendor pin: `vendor/open-webui` @ `dd63cdd5ee1124ca10ac73bdea8fae7744dc5be5`.

Current license file: `vendor/open-webui/LICENSE` (“Open WebUI License”).

Clauses 1–3 (BSD-style notice):

1. Source redistributions retain the copyright notice, conditions, and
   disclaimer.
2. Binary redistributions reproduce that notice in documentation and/or
   accompanying materials.
3. Copyright holder / contributor names are not used to endorse or promote
   derived products without written permission.

Clause 4 (branding): altering or removing “Open WebUI” branding is
prohibited **except** (i) deployments/distributions whose end users do not
exceed **fifty (50)** in any rolling thirty (30) day period; (ii) written
permission; or (iii) an enterprise license.

`LICENSE_HISTORY` keeps earlier terms for older material: pre-`60d84a3`
three-clause BSD (Timothy Jaeryang Baek), and pre-`a76068d` MIT.

Under the personal-use headcount above, clause 4 exception (i) is the
basis for rebranding and rewriting. Clauses 1–3 and `LICENSE_HISTORY`
still apply to any redistribution of covered source or binaries.

## Notice practice for this repo

Even for personal use, keep provenance cheap and durable:

- Retain Open WebUI / historical copyright notices in
  `docs/legal-notices.md` if and when covered source is copied into Dokk
  trees or shipped in binaries.
- Do not use Open WebUI contributor names to endorse Dokk.
- Map rewritten or ported modules to vendor `file:line` (internal
  `x-source` discipline), including behavior reimplemented in Rust.

`docs/legal-notices.md` is created when the first covered copy lands, not
before.

## Gate if the product opens up

If Dokk is ever offered beyond the household / 50-user rolling window:

- Clause 4 exception (i) no longer applies.
- Rebranding and UI-identifier changes that clause 4 restricts would need
  permission or an enterprise license, or the Open WebUI branding rules
  would have to be re-evaluated before any further distribution.
- This gate lives in **docs and release checklists**, not in runtime code.

Until that happens, treat the 50-user assumption as a product constraint
and re-read this file before any public release, multi-tenant hosting, or
invite-based signup beyond the household.

## Other open-source inputs

oikb (`https://github.com/open-webui/oikb`) is the planned knowledge-base
sync companion. Its license must be recorded in `docs/legal-notices.md`
when it is vendored, packaged, or shipped. Until then it is an external
tool the owned server must speak to over HTTP.

Mac Ollama, Tailscale, and model-provider APIs are separate services with
their own terms; they are not relicensed by this file.
