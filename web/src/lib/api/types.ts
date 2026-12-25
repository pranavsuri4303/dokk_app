/**
 * Wire types mirror docs/api/domains/*.json exactly (field casing and timestamp
 * units); app types are normalized at this boundary.
 */

export interface SessionCredentials {
    session_id: string;
    token: string | null;
    token_type: string;
    /** Absolute Unix SECONDS (never a relative duration). */
    expires_at: number;
    refresh_token?: string | null;
    /** Absolute Unix SECONDS. */
    refresh_expires_at: number;
}

export interface SessionRequestPayload {
    name: string;
    redirect_uri: string;
    state: string;
    code_challenge: string;
}

export interface SessionRequestResponse {
    session_id: string;
}

export interface UserProfile {
    id: string;
    email: string;
    name: string;
    role: string;
    profile_image_url: string | null;
}

export interface ChatListItem {
    id: string;
    title: string;
    /** Unix SECONDS. */
    updated_at: number;
    /** Unix SECONDS. */
    created_at: number;
    last_read_at?: number | null;
    snippet?: string | null;
    active?: boolean;
    pending_approval?: boolean;
    archived?: boolean;
}

export interface ChatHistoryMessage {
    id: string;
    parentId?: string | null;
    childrenIds?: string[];
    role: string;
    content?: string | Array<unknown> | null;
    /** Unix SECONDS. */
    timestamp?: number | null;
    model?: string | null;
    done?: boolean | null;
}

export interface ChatHistory {
    /** camelCase per contract rule 1. */
    currentId: string | null;
    messages: Record<string, ChatHistoryMessage>;
}

export interface ChatResponse {
    id: string;
    title?: string;
    chat?: {
        history?: ChatHistory;
        /** Nested chat timestamp is Unix MILLISECONDS. */
        timestamp?: number;
        models?: string[];
        title?: string;
    };
    /** Unix SECONDS. */
    updated_at: number;
    /** Unix SECONDS. */
    created_at: number;
    archived: boolean;
    write_access?: boolean;
}

export interface ModelListItem {
    id: string;
    name: string;
}

export interface CompletionMessage {
    role: "user" | "assistant" | "system";
    content: string;
}

export interface CompletionChunk {
    choices?: Array<{
        delta?: { role?: string; content?: string };
        finish_reason?: string | null;
    }>;
}

/** Normalized session tokens held in memory only. */
export interface SessionTokens {
    /** PKCE auth-session row id — never used as the completions session_id (that is the socket sid). */
    sessionId: string;
    accessToken: string;
    refreshToken: string | null;
    /** Absolute Unix MILLISECONDS, converted explicitly from credentials.expires_at seconds. */
    expiresAtMs: number;
    refreshExpiresAtMs: number;
}

export type ChatRole = "user" | "assistant" | "system" | "tool" | "citation";

export interface AppMessage {
    id: string;
    role: ChatRole;
    content: string;
    /** Unix SECONDS (message timestamps are seconds; chat timestamps are milliseconds). */
    timestampSec: number | null;
    done: boolean;
}

export interface ChatSummary {
    id: string;
    title: string;
    updatedAtSec: number;
}

export interface ModelSummary {
    id: string;
    name: string;
}
