---
name: dokk-contract-slice
description: Mine a vendor router into a per-domain contract slice at docs/api/domains/<domain>.json with x-source citations. Use when adding or updating a domain contract slice (J1).
---

# Contract slice <domain>

Mine `docs/api/domains/<domain>.json` from the vendored server (J1, plan §5.2).

1. `git submodule update --init --depth 1` if vendor/ is empty. NEVER edit vendor/.
2. Read `vendor/open-webui/backend/open_webui/routers/<domain>.py` and
   `models/<domain>.py`. Exemplar slices: `docs/api/domains/chats.json`,
   `auths.json`.
3. Every path/field cites `x-source: vendor/open-webui@dd63cdd5 <path>:<line>`.
   Citation mechanics the gate enforces (`scripts/check-citations.py`):
   - cited lines must exist and carry the evidence; single-line citations must
     be non-empty; ranges validate bounds.
   - bare `:NNN` continuation refs resolve against the file mentioned
     IMMEDIATELY BEFORE them — keep file order honest.
   - a parenthetical identifier right after file:line (`(get_models)`) must
     appear within the cited range ±3 lines.
   - never cite Dokk's own code as ground truth (circular); implementation
     pointers belong in `x-dokk-note`, not `x-source`.
   Record units explicitly (seconds vs ms), casing (`currentId` not
   `current_id`), and auth kind (API key vs session).
4. Append-only; never invent fields — undocumented = absent (rule 4).
   Ambiguous pydantic → mark `x-dokk-needs-human` and stop; T2 takes over.
5. Gates before handoff: `python3 scripts/check-citations.py --domains <domain>`
   must print OK, and `make contract-check` (domain-safe). The aggregate is
   integrator-generated on main — never run `make contract` in a lane.
   Nonsensical server behavior → normalize note + `docs/upstream-candidates.md`
   entry (P6), never silent mirroring.

Invariants: `docs/agents/_invariants.md`. Own nothing beyond your slice.
