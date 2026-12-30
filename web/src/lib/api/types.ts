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

/** `POST /api/v1/auths/signup` and `/signin` response (contract `AuthResponse`). */
export interface AuthResponse {
    token: string;
    token_type: string;
    /** Dokk-native refresh JWT carried in the body. */
    refresh_token: string;
    /** Absolute Unix SECONDS. */
    expires_at: number;
    id: string;
    email: string;
    name: string;
    role: string;
    profile_image_url: string | null;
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
    accessToken: string;
    refreshToken: string | null;
    /** Absolute Unix MILLISECONDS, converted explicitly from wire expires_at seconds. */
    expiresAtMs: number;
}

/** Normalized sign-in/sign-up result: tokens plus the profile from the AuthResponse. */
export interface AuthSession {
    tokens: SessionTokens;
    user: UserProfile;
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

/** `GET /api/v1/approvals/pending` item (camelCase, approvals.json slice). */
export interface ApprovalView {
    id: string;
    sessionId: string;
    toolName: string;
    subject?: string | null;
    status: "pending" | "allowed" | "rejected" | "cancelled";
    createdAt: string;
    expiresAt?: string | null;
}

/** `GET /api/v1/workspaces` item, normalized to the fields the Files panel needs. */
export interface WorkspaceView {
    id: string;
    title: string;
    /** Main directory of the default environment. */
    path: string;
    sessionIds: string[];
    /** Physical paths of the ordered resources (main first), from `environment.resources`. */
    resources: string[];
}

/** One directory entry (workspace-files.json `WorkspaceFileEntry`). */
export interface WorkspaceFileEntry {
    name: string;
    /** Workspace-relative POSIX path (relative to the containing root). */
    path: string;
    kind: "file" | "directory";
    hidden: boolean;
    size?: number;
}

/** `GET /files` response (workspace-files.json `WorkspaceFilesListing`). */
export interface WorkspaceFilesListing {
    path: string;
    entries: WorkspaceFileEntry[];
    truncated: boolean;
    incomplete: boolean;
}

/** `GET /file/stat` response (workspace-files.json `WorkspaceFileStat`). */
export interface WorkspaceFileStat {
    path: string;
    absolutePath: string;
    kind: "file" | "directory";
    bytes?: number;
    version: string;
}

/** `GET /file/text` response (workspace-files.json `WorkspaceFileText`). */
export interface WorkspaceFileText {
    path: string;
    absolutePath: string;
    kind: "file";
    bytes: number;
    version: string;
    /** 1-based first line of this page. */
    offset: number;
    /** Number of lines in this page. */
    lines: number;
    text: string;
    eof: boolean;
}

/** `POST /files/search` request body (workspace-files.json `WorkspaceFilesSearchRequest`). */
export interface WorkspaceFilesSearchRequest {
    query: string;
    excludedPaths?: string[];
    includeHidden?: boolean;
    respectGitignore?: boolean;
}

/** One search match (workspace-files.json `WorkspaceFileSearchMatch`). */
export interface WorkspaceFileSearchMatch {
    path: string;
    name: string;
    kind: "file" | "directory";
}

/** `POST /files/search` response (workspace-files.json `WorkspaceFilesSearchResult`). */
export interface WorkspaceFilesSearchResult {
    matches: WorkspaceFileSearchMatch[];
    truncated: boolean;
    incomplete: boolean;
}

/** One changed file (workspace-changes.json `WorkspaceChangeFile`). */
export interface WorkspaceChangeFile {
    /** Workspace-relative POSIX path (new side for a rename/copy). */
    path: string;
    status:
        | "added"
        | "modified"
        | "deleted"
        | "renamed"
        | "copied"
        | "untracked"
        | "conflicted";
    /** True when the change is at least partly staged. */
    staged: boolean;
    additions?: number;
    deletions?: number;
    binary: boolean;
}

/** `GET /changes` response (workspace-changes.json `WorkspaceChanges`). */
export interface WorkspaceChanges {
    /** False when the main root is not inside a git repository. */
    git: boolean;
    root: string;
    branch?: string;
    head?: string;
    base?: string;
    files: WorkspaceChangeFile[];
    truncated: boolean;
}

/** `GET /changes/diff` response (workspace-changes.json `WorkspaceChangeDiff`). */
export interface WorkspaceChangeDiff {
    path: string;
    /** Unified diff text (empty for binary or unchanged files). */
    diff: string;
    binary: boolean;
    truncated: boolean;
}
