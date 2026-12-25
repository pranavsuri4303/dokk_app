import { apiJson } from "./http";
import type {
    AppMessage,
    ChatHistory,
    ChatHistoryMessage,
    ChatListItem,
    ChatResponse,
    ChatRole,
    ChatSummary,
} from "./types";

export const CHATS_PATH = "/api/v1/chats/";

export async function listChats(
    token: string,
    signal?: AbortSignal,
): Promise<ChatSummary[]> {
    const items = await apiJson<ChatListItem[]>(CHATS_PATH, { token, signal });
    const list = Array.isArray(items) ? items : [];
    return list.map((item) => ({
        id: item.id,
        title: item.title?.trim() ? item.title : "New chat",
        updatedAtSec: item.updated_at,
    }));
}

export async function getChat(
    token: string,
    chatId: string,
    signal?: AbortSignal,
): Promise<ChatResponse> {
    return apiJson<ChatResponse>(
        `/api/v1/chats/${encodeURIComponent(chatId)}`,
        {
            token,
            signal,
        },
    );
}

function normalizeRole(role: string): ChatRole {
    return role === "user" || role === "system" ? role : "assistant";
}

/**
 * Flatten the history DAG (contract rule 1): walk currentId → parentId to the
 * root, reverse, map to an ordered list. Cycle- and orphan-safe; message
 * timestamps stay Unix SECONDS.
 */
export function flattenHistory(history: ChatHistory | undefined): AppMessage[] {
    const messages = history?.messages;
    if (!messages || typeof messages !== "object") return [];
    const chain: ChatHistoryMessage[] = [];
    const seen = new Set<string>();
    let currentId: string | null = history?.currentId ?? null;
    while (currentId && !seen.has(currentId)) {
        const node = messages[currentId];
        if (!node) break;
        seen.add(currentId);
        chain.push(node);
        currentId = typeof node.parentId === "string" ? node.parentId : null;
    }
    chain.reverse();
    return chain.map((node) => ({
        id: node.id,
        role: normalizeRole(node.role),
        content: typeof node.content === "string" ? node.content : "",
        timestampSec:
            typeof node.timestamp === "number" ? node.timestamp : null,
        done: node.done !== false,
    }));
}
