/** Decodes `/ws/socket.io` `events` envelopes — mirrors the Rust decoder semantics. */

export type RealtimeEvent =
    | { type: "delta"; chatId: string; messageId: string; text: string }
    | {
          type: "reasoningDelta";
          chatId: string;
          messageId: string;
          text: string;
      }
    | {
          type: "toolItem";
          chatId: string;
          messageId: string;
          item: unknown;
          completed: boolean;
      }
    | { type: "source"; chatId: string; messageId: string; source: unknown }
    | { type: "status"; chatId: string; messageId: string; status: unknown }
    | { type: "done"; chatId: string; messageId: string; title: string | null }
    | { type: "error"; chatId: string; messageId: string; message: string }
    | { type: "title"; chatId: string; title: string }
    | {
          type: "toolCall";
          chatId: string;
          messageId: string;
          call: ToolCallEvent;
      }
    | { type: "approvalRequest"; approval: ApprovalNotice }
    | { type: "approvalDecided"; id: string; status: string }
    | { type: "unrecognized"; envelope: unknown };

export interface ToolCallEvent {
    callId: string;
    name: string;
    title?: string | null;
    kind?: string | null;
    status?: string | null;
    rawInput?: unknown;
}

/** Decoded `approval:request` notice (snake_case → camelCase). */
export interface ApprovalNotice {
    id: string;
    sessionId: string;
    toolName: string;
    subject: string | null;
    status: string;
}

const DELTA_OUTPUT_TEXT = "response.output_text.delta";
const DELTA_REASONING_TEXT = "response.reasoning_text.delta";
const ITEM_ADDED = "response.output_item.added";
const ITEM_DONE = "response.output_item.done";

type JsonRecord = Record<string, unknown>;

function asRecord(value: unknown): JsonRecord | null {
    return typeof value === "object" && value !== null && !Array.isArray(value)
        ? (value as JsonRecord)
        : null;
}

function asString(value: unknown): string | null {
    return typeof value === "string" ? value : null;
}

function errorMessage(error: unknown): string {
    const record = asRecord(error);
    // chat:message:error wraps its payload as {error: {content}}; chat:completion
    // passes the {content} object directly.
    const unwrapped = record && "error" in record ? record.error : error;
    const inner = asRecord(unwrapped);
    const content = inner && "content" in inner ? inner.content : unwrapped;
    if (typeof content === "string") return content;
    try {
        return JSON.stringify(content) ?? "Unknown error";
    } catch {
        return "Unknown error";
    }
}

export function decodeEnvelope(value: unknown): RealtimeEvent[] {
    const envelope = asRecord(value);
    if (!envelope) return [];
    if (envelope.internal === true) return []; // internal/subagent events are not rendered (rule 5)
    const data = asRecord(envelope.data);
    const kind = data ? asString(data.type) : null;

    // Data-only user-room notices carry no chat_id/message_id.
    if (data && kind === "approval:request") {
        const inner = asRecord(data.data);
        return [
            {
                type: "approvalRequest",
                approval: {
                    id: asString(inner?.id) ?? "",
                    sessionId: asString(inner?.session_id) ?? "",
                    toolName: asString(inner?.tool_name) ?? "tool",
                    subject: inner?.subject ? asString(inner.subject) : null,
                    status: asString(inner?.status) ?? "pending",
                },
            },
        ];
    }
    if (data && kind === "approval:decided") {
        const inner = asRecord(data.data);
        return [
            {
                type: "approvalDecided",
                id: asString(inner?.id) ?? "",
                status: asString(inner?.status) ?? "",
            },
        ];
    }

    const chatId = asString(envelope.chat_id);
    const messageId = asString(envelope.message_id);
    if (!data || !kind || !chatId || !messageId) return [];
    const inner = data.data;
    switch (kind) {
        case "response:completion":
            return decodeResponseCompletion(chatId, messageId, inner);
        case "chat:completion":
            return decodeChatCompletion(chatId, messageId, inner);
        case "source":
            return [{ type: "source", chatId, messageId, source: inner }];
        case "status":
            return [{ type: "status", chatId, messageId, status: inner }];
        case "agent:tool": {
            const record = asRecord(inner) ?? {};
            return [
                {
                    type: "toolCall",
                    chatId,
                    messageId,
                    call: {
                        callId: asString(record.callId) ?? "",
                        name: asString(record.name) ?? "tool",
                        title: record.title ? asString(record.title) : null,
                        kind: record.kind ? asString(record.kind) : null,
                        status: record.status ? asString(record.status) : null,
                        rawInput: record.rawInput ?? null,
                    },
                },
            ];
        }
        case "chat:message:error":
            return [
                {
                    type: "error",
                    chatId,
                    messageId,
                    message: errorMessage(inner),
                },
            ];
        case "chat:title": {
            const title = asString(inner);
            return title ? [{ type: "title", chatId, title }] : [];
        }
        default:
            return [];
    }
}

function decodeResponseCompletion(
    chatId: string,
    messageId: string,
    inner: unknown,
): RealtimeEvent[] {
    const data = asRecord(inner);
    const type = data ? asString(data.type) : null;
    if (!data || !type) return [];
    if (type === DELTA_OUTPUT_TEXT || type === DELTA_REASONING_TEXT) {
        const delta = asString(data.delta);
        if (delta === null) return [];
        return [
            {
                type: type === DELTA_OUTPUT_TEXT ? "delta" : "reasoningDelta",
                chatId,
                messageId,
                text: delta,
            },
        ];
    }
    if (type === ITEM_ADDED || type === ITEM_DONE) {
        if (!("item" in data)) return [];
        return [
            {
                type: "toolItem",
                chatId,
                messageId,
                item: data.item,
                completed: type === ITEM_DONE,
            },
        ];
    }
    return [];
}

function decodeChatCompletion(
    chatId: string,
    messageId: string,
    inner: unknown,
): RealtimeEvent[] {
    const data = asRecord(inner);
    if (!data) return [];
    const events: RealtimeEvent[] = [];
    if (data.done === true) {
        if (data.error !== null && data.error !== undefined) {
            events.push({
                type: "error",
                chatId,
                messageId,
                message: errorMessage(data.error),
            });
        }
        const title = asString(data.title);
        events.push({
            type: "done",
            chatId,
            messageId,
            title: title && title.length > 0 ? title : null,
        });
    }
    return events;
}

/** Tool display name from output-item JSON (matches DokkEventParsers.parseToolName). */
export function toolNameFromItem(item: unknown): string {
    const record = asRecord(item);
    if (!record) return "tool";
    const name = asString(record.name);
    if (name) return name;
    const type = asString(record.type);
    if (type) {
        if (type === "function_call") {
            const fn = asRecord(record.function);
            const fnName = fn ? asString(fn.name) : null;
            if (fnName) return fnName;
        }
        if (type === "web_search_call") return "web search";
        return type;
    }
    return "tool";
}

/** Citation title/url from source JSON (matches DokkEventParsers.parseCitation). */
export function citationFromSource(
    value: unknown,
): { title: string; url: string } | null {
    const record = asRecord(value);
    const source = record ? asRecord(record.source) : null;
    if (!record || !source) return null;
    let url = asString(source.url) ?? "";
    if (!url && Array.isArray(record.metadata)) {
        const first = asRecord(record.metadata[0]);
        url = first ? (asString(first.source) ?? "") : "";
    }
    return { title: asString(source.name) ?? "source", url };
}
