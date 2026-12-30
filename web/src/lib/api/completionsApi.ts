import { apiRequest } from "./http";
import type { CompletionMessage } from "./types";

export const COMPLETIONS_PATH = "/api/chat/completions";

export interface CompletionInput {
    model: string;
    messages: CompletionMessage[];
    assistantMessageId: string;
    chatId: string | null;
    /** Live socket.io connection id (sid) — null when no socket is connected. */
    sessionId: string | null;
    /** Dokk-native per-turn permission mode (defaults to "supervised"). */
    permissionMode: string;
}

/**
 * Contract rule 3 quad: model + messages + id + stream:true, plus chat_id for
 * existing chats or parent_id:null for the vendor-native new-chat path.
 * session_id is the live socket sid when connected and omitted otherwise —
 * never fabricated (it is NOT the PKCE auth session id).
 */
export function buildCompletionBody(
    input: CompletionInput,
): Record<string, unknown> {
    const body: Record<string, unknown> = {
        model: input.model,
        messages: input.messages,
        id: input.assistantMessageId,
        stream: true,
    };
    if (input.chatId) body.chat_id = input.chatId;
    else body.parent_id = null;
    if (input.sessionId) body.session_id = input.sessionId;
    body.permission_mode = input.permissionMode;
    return body;
}

export async function postCompletion(
    token: string,
    body: Record<string, unknown>,
    signal?: AbortSignal,
): Promise<Response> {
    return apiRequest(COMPLETIONS_PATH, {
        method: "POST",
        token,
        body,
        signal,
    });
}
