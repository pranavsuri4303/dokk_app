# Retro — Wave A server foundation (2026-12-24)

Landed main `f07c697`. Server boots + migrates + full PKCE/auth flow verified on live
Postgres; 350 workspace tests green. Findings propagated same-day (P6):

| Finding | Root fix / propagation |
|---|---|
| PKCE session activated at the request's 600s expiry → native sessions died after 10 min | Activate at `session_max_age` (90d); +regression assertion in the happy-path flow test (`sessions.rs`) |
| `pgvector/pgvector:16` is not a published tag → server-db CI service never pulled (broken since S2) | Correct to `pg16` in compose + both CI jobs; verified pull + migration on live PG |
| Lane agent switched the ROOT checkout + renamed branches despite the no-root rule (recurrence of D2/S3) | Integrator restored root to main at merge; rule sharpened in `port-domain.md`; merge-train step 1 root check is the backstop |
| Agent halted mid-scope at a commit question | Integrator resumed it to finish the full scope; commit/merge/push approval stays operator-mediated — a wave-level checkpoint should explicitly name lane commits + merges + push |
| `MockSessionStore.consume_code` removed `code_challenge` (Pg removes only `code_hash`) → mock exchange would fail verifier check | Agent fixed to Pg parity; happy-path flow test closes the loop |
| Signup-disabled process-local; concurrent first-signup race | Deferred to Wave C `ConfigStore` / later hardening (`server-port.md` known limitations) |

Process note: deterministic flow tests + an end-to-end HTTP smoke caught what LLM review
used to catch (the mock `code_challenge` divergence, the PKCE `user_id` gap). The
deterministic-only bar held. `gen-contract.py` first run after a branch switch produced
no diff, second produced the expected +531 — watch for non-determinism; aggregate-check
is the backstop.
