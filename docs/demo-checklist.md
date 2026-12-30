# Demo checklist — Wave 3 "alive" prototype

Run `make demo` from the repo root. It boots the dev Postgres, the owned server
(`:18080`), and the SvelteKit web app (`:5173`). Ctrl-C stops both.

## Walkthrough

1. **Sign up.** On http://127.0.0.1:5173, create an account. The first account
   becomes admin (fresh dev DB). The migration seeds two offline demo models.
2. **Stream a reply (direct provider fallback).** Pick **Demo Assistant (offline)**
   in the header model picker and send a message. The reply streams with no
   network and no API key — this is the fallback for the direct-provider path
   (Ollama / any OpenAI-compatible endpoint work when configured).
3. **Drive an ACP agent (headline).** Pick **Demo ACP Agent** and send a message.
   The bundled `scripts/demo-acp-agent.mjs` speaks ACP v2 over stdio:
   - it streams a message,
   - emits a tool call (`Run the test suite`),
   - raises a **pending approval**.
4. **Approve / reject.** An **Approval needed** card appears. Click **Allow once** →
   the tool completes and the agent finishes. Send a second message and click
   **Reject** → the tool is cancelled and the agent finishes. The decision is
   enforced server-side: the ACP connector only answers the agent's
   `session/request_permission` after the durable approval is decided.

## What's demoed

- Sign-in, chat list, model picker, streamed replies.
- ACP external-agent connector (real JSON-RPC/NDJSON stdio, v2 handshake).
- Tool-call cards + enforced approval round-trip (allow-once / reject).

## Fallbacks

- **Real direct provider:** set `DOKK_OPENAI_BASE_URL`/`DOKK_OPENAI_API_KEY`, or
  start Ollama (`ollama serve`) and create a model with `base_model_id` `ollama:`.
- **Real ACP agent (e.g. Claude Code):** add a model whose `base_model_id` is
  `acp:` and whose `meta.acp` is `{"command":"claude","args":["--acp"],"display_name":"Claude Code"}`.
  No code change — the connector drives any ACP agent on `PATH`.
