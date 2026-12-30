#!/usr/bin/env node
/**
 * Demo ACP agent — a dependency-free ACP v2 (Agent Client Protocol) agent over
 * stdio. Streams a message, emits an approval-gated tool call, and completes or
 * cancels it based on the client's permission decision. Used by `make demo` to
 * exercise Dokk's ACP connector + approval flow without external agents.
 *
 * Protocol: newline-delimited JSON-RPC 2.0 on stdin/stdout (agentclientprotocol.com).
 */
import { createInterface } from "node:readline";

const send = (obj) => process.stdout.write(JSON.stringify(obj) + "\n");
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

let nextSessionId = 1;
let nextRequestId = 1;
let session = null; // { id, model, mode }
const pending = new Map(); // request id -> resolve(result)

function rpcResult(id, result) {
  return { jsonrpc: "2.0", id, result };
}
function rpcError(id, code, message) {
  return { jsonrpc: "2.0", id, error: { code, message } };
}
function update(update) {
  return { jsonrpc: "2.0", method: "session/update", params: { sessionId: session.id, update } };
}

function configOptions(model, mode) {
  return [
    { configId: "model", name: "Model", category: "model", type: "select", currentValue: model,
      options: [{ value: "demo-fast", name: "Demo Fast" }, { value: "demo-smart", name: "Demo Smart" }] },
    { configId: "mode", name: "Mode", category: "mode", type: "select", currentValue: mode,
      options: [{ value: "ask", name: "Ask" }, { value: "code", name: "Code" }] },
  ];
}

async function runTurn() {
  send(update({ sessionUpdate: "state_update", state: "running" }));
  for (const text of [
    "I'll run the test suite to make sure everything is green.",
    " Spawning the test command…",
  ]) {
    send(update({ sessionUpdate: "agent_message_chunk", messageId: "m_1", content: { type: "text", text } }));
    await sleep(350);
  }

  send(update({ sessionUpdate: "tool_call_update", toolCallId: "call_1", title: "Run the test suite",
    kind: "execute", status: "pending", rawInput: { command: "cargo test --quiet" } }));
  await sleep(250);

  const reqId = nextRequestId++;
  const permission = new Promise((resolve) => pending.set(reqId, resolve));
  send({ jsonrpc: "2.0", id: reqId, method: "session/request_permission", params: {
    sessionId: session.id,
    title: "Run the test suite?",
    description: "Execute `cargo test --quiet` in the workspace.",
    subject: { type: "command", command: "cargo test --quiet", cwd: process.cwd(), toolCallId: "call_1" },
    options: [
      { optionId: "allow-once", name: "Allow once", kind: "allow_once" },
      { optionId: "allow-always", name: "Allow always", kind: "allow_always" },
      { optionId: "reject-once", name: "Reject", kind: "reject_once" },
    ],
  } });
  send(update({ sessionUpdate: "state_update", state: "requires_action" }));
  const decision = await permission;

  const outcome = decision?.result?.outcome?.outcome;
  const optionId = decision?.result?.outcome?.optionId;
  if (outcome === "selected" && optionId === "allow-once") {
    send(update({ sessionUpdate: "tool_call_update", toolCallId: "call_1", title: "Run the test suite",
      kind: "execute", status: "in_progress" }));
    send(update({ sessionUpdate: "tool_call_content_chunk", toolCallId: "call_1",
      content: { type: "content", content: { type: "text", text: "3 passed, 0 failed" } } }));
    await sleep(400);
    send(update({ sessionUpdate: "tool_call_update", toolCallId: "call_1", title: "Run the test suite",
      kind: "execute", status: "completed",
      content: [{ type: "content", content: { type: "text", text: "3 passed, 0 failed" } }] }));
    send(update({ sessionUpdate: "agent_message_chunk", messageId: "m_1", content: { type: "text", text: " All tests passed." } }));
  } else {
    send(update({ sessionUpdate: "tool_call_update", toolCallId: "call_1", title: "Run the test suite",
      kind: "execute", status: "cancelled" }));
    send(update({ sessionUpdate: "agent_message_chunk", messageId: "m_1", content: { type: "text", text: " Understood — I'll skip the tests." } }));
  }
  send(update({ sessionUpdate: "state_update", state: "idle", stopReason: "end_turn" }));
}

function handleRequest(msg) {
  const { id, method, params } = msg;
  switch (method) {
    case "initialize":
      return rpcResult(id, { protocolVersion: 2, capabilities: { session: {} },
        info: { name: "demo-acp-agent", version: "0.1.0" }, authMethods: [] });
    case "session/new":
      session = { id: `sess_${nextSessionId++}`, model: "demo-fast", mode: "ask" };
      return rpcResult(id, { sessionId: session.id, configOptions: configOptions(session.model, session.mode), availableCommands: [] });
    case "session/prompt": {
      const ack = rpcResult(id, { messageId: "u_1" });
      send(ack);
      void runTurn();
      return null;
    }
    case "session/set_config_option":
      if (params?.configId === "model") session.model = params.value;
      if (params?.configId === "mode") session.mode = params.value;
      return rpcResult(id, { configOptions: configOptions(session.model, session.mode) });
    case "session/close":
      session = null;
      return rpcResult(id, {});
    default:
      return rpcError(id, -32601, `method not found: ${method}`);
  }
}

const rl = createInterface({ input: process.stdin, crlfDelay: Infinity });
rl.on("line", (line) => {
  const trimmed = line.trim();
  if (!trimmed) return;
  let msg;
  try {
    msg = JSON.parse(trimmed);
  } catch {
    return;
  }
  if (msg.id !== undefined && (msg.result !== undefined || msg.error !== undefined)) {
    const resolve = pending.get(msg.id);
    if (resolve) {
      pending.delete(msg.id);
      resolve(msg);
    }
    return;
  }
  if (msg.method === "session/cancel") {
    if (session) send(update({ sessionUpdate: "state_update", state: "idle", stopReason: "cancelled" }));
    return;
  }
  if (msg.method !== undefined) {
    const result = handleRequest(msg);
    if (result) send(result);
  }
});
