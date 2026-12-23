---
description: J1 contract-miner job card — mine a vendor router into a per-domain contract slice
---

# /contract-slice <domain>

Mine `docs/api/domains/<domain>.json` from the vendored server (J1, plan §5.2).

1. `git submodule update --init --depth 1` if vendor/ is empty. NEVER edit vendor/.
2. Read `vendor/open-webui/backend/open_webui/routers/<domain>.py` and
   `models/<domain>.py`. Exemplar slices: `docs/api/domains/chats.json`,
   `auths.json`.
3. Every path/field cites `x-source: vendor/open-webui/<path>:<line>` (the line
   must actually contain the evidence — a gate validates citations). Record
   units explicitly (seconds vs ms), casing (`currentId` not `current_id`),
   and auth kind (API key vs session).
4. Append-only; never invent fields — undocumented = absent (rule 4).
   Ambiguous pydantic → mark `x-dokk-needs-human` and stop; T2 takes over.
5. Gate: `make contract-check`. Nonsensical server behavior → normalize note +
   `docs/upstream-candidates.md` entry (P6), never silent mirroring.

Invariants: `docs/agents/_invariants.md`. Own nothing beyond your slice.