import { describeError, isAbortError } from "../api/http";
import {
    listFiles,
    listWorkspaces,
    readFileRaw,
    readFileText,
    searchFiles,
    statFile,
} from "../api/workspaceFilesApi";
import type {
    WorkspaceFileEntry,
    WorkspaceFileSearchMatch,
    WorkspaceFileStat,
    WorkspaceView,
} from "../api/types";
import { classifyFile, mimeFor } from "../files/kind";
import { parseTable, renderMarkdown } from "../files/render";
import { auth } from "./auth.svelte";
import { chat } from "./chat.svelte";

/** Lines fetched per text/code page (contract caps a page at 5000). */
const PAGE_LINES = 2000;
/** Markdown/CSV are read as a single page; larger files are truncated. */
const FULL_PAGE_LINES = 5000;

const PREFS_KEY = "dokk.wsFiles.prefs";

interface DirState {
    path: string;
    entries: WorkspaceFileEntry[];
    loading: boolean;
    loaded: boolean;
    error: string | null;
    truncated: boolean;
    incomplete: boolean;
    expanded: boolean;
}

interface TextPreview {
    status: "text";
    lines: string[];
    startLine: number;
    eof: boolean;
    version: string;
    bytes: number;
    diff: boolean;
    loadingMore: boolean;
}

export type Preview =
    | { status: "idle" }
    | { status: "loading" }
    | { status: "error"; message: string }
    | { status: "unsupported"; message: string; extension: string }
    | { status: "markdown"; html: string; version: string }
    | TextPreview
    | { status: "table"; rows: string[][]; version: string; truncated: boolean }
    | { status: "image"; url: string; version: string }
    | { status: "pdf"; url: string; version: string };

class WorkspaceFilesStore {
    open = $state(false);
    workspaces = $state<WorkspaceView[]>([]);
    workspacesLoading = $state(false);
    workspacesError = $state<string | null>(null);
    selectedWorkspaceId = $state<string | null>(null);

    showHidden = $state(false);
    respectIgnore = $state(false);

    dirs = $state<Record<string, DirState>>({});

    currentPath = $state<string | null>(null);
    currentLine = $state<number | null>(null);
    stat = $state<WorkspaceFileStat | null>(null);
    preview = $state<Preview>({ status: "idle" });

    searchQuery = $state("");
    searchMatches = $state<WorkspaceFileSearchMatch[]>([]);
    searchLoading = $state(false);
    searchError = $state<string | null>(null);
    searchTruncated = $state(false);

    private objectUrl: string | null = null;
    private epoch = 0;
    private searchEpoch = 0;

    get selectedWorkspace(): WorkspaceView | null {
        return (
            this.workspaces.find(
                (workspace) => workspace.id === this.selectedWorkspaceId,
            ) ?? null
        );
    }

    /** Load workspaces once and default-select the active chat's workspace. */
    async ensureLoaded(): Promise<void> {
        if (this.workspaces.length > 0 || this.workspacesLoading) return;
        await this.loadWorkspaces();
    }

    async loadWorkspaces(): Promise<void> {
        this.workspacesLoading = true;
        this.workspacesError = null;
        try {
            const token = await auth.ensureFreshToken();
            const workspaces = await listWorkspaces(token);
            this.workspaces = workspaces;
            if (workspaces.length === 0) {
                this.selectedWorkspaceId = null;
                return;
            }
            const active = chat.activeChatId;
            const preferred =
                (active &&
                    workspaces.find((workspace) =>
                        workspace.sessionIds.includes(active),
                    )) ||
                workspaces[0];
            await this.selectWorkspace(preferred.id);
        } catch (error) {
            if (!isAbortError(error))
                this.workspacesError = describeError(error);
        } finally {
            this.workspacesLoading = false;
        }
    }

    async selectWorkspace(id: string): Promise<void> {
        if (this.selectedWorkspaceId === id) return;
        this.selectedWorkspaceId = id;
        this.epoch += 1;
        this.dirs = {};
        this.currentPath = null;
        this.currentLine = null;
        this.stat = null;
        this.preview = { status: "idle" };
        this.clearSearch();
        this.revokeObjectUrl();
        this.loadPrefs(id);
        await this.loadDir("");
    }

    async openFile(path: string, line: number | null = null): Promise<void> {
        this.open = true;
        await this.ensureLoaded();
        if (!this.selectedWorkspaceId) {
            this.preview = {
                status: "error",
                message: "No workspace is available to open this file.",
            };
            return;
        }
        this.currentPath = path;
        this.currentLine = line;
        this.stat = null;
        await this.loadPreview(path);
    }

    async loadPreview(path: string): Promise<void> {
        if (!this.selectedWorkspaceId) return;
        this.preview = { status: "loading" };
        const epoch = this.epoch;
        const workspaceId = this.selectedWorkspaceId;
        try {
            const token = await auth.ensureFreshToken();
            const stat = await statFile(token, workspaceId, path);
            if (this.epoch !== epoch || this.currentPath !== path) return;
            this.stat = stat;
            const kind = classifyFile(path);
            if (kind.renderer === "unsupported") {
                this.preview = {
                    status: "unsupported",
                    extension: kind.extension,
                    message:
                        kind.message ??
                        "Preview is not available for this file type yet.",
                };
                return;
            }
            if (kind.renderer === "image" || kind.renderer === "pdf") {
                const blob = await readFileRaw(token, workspaceId, { path });
                if (this.epoch !== epoch || this.currentPath !== path) return;
                this.revokeObjectUrl();
                const typed = new Blob([blob], {
                    type: mimeFor(kind.renderer, kind.extension),
                });
                this.objectUrl = URL.createObjectURL(typed);
                this.preview = {
                    status: kind.renderer,
                    url: this.objectUrl,
                    version: stat.version,
                };
                return;
            }
            if (kind.renderer === "markdown") {
                const page = await readFileText(token, workspaceId, {
                    path,
                    limit: FULL_PAGE_LINES,
                });
                if (this.epoch !== epoch || this.currentPath !== path) return;
                const html = await renderMarkdown(page.text);
                if (this.epoch !== epoch || this.currentPath !== path) return;
                this.preview = {
                    status: "markdown",
                    html,
                    version: page.version,
                };
                return;
            }
            if (kind.renderer === "table") {
                const page = await readFileText(token, workspaceId, {
                    path,
                    limit: FULL_PAGE_LINES,
                });
                if (this.epoch !== epoch || this.currentPath !== path) return;
                this.preview = {
                    status: "table",
                    rows: parseTable(page.text, kind.tableDelimiter ?? ","),
                    version: page.version,
                    truncated: !page.eof,
                };
                return;
            }
            const page = await readFileText(token, workspaceId, {
                path,
                offset: 1,
                limit: PAGE_LINES,
            });
            if (this.epoch !== epoch || this.currentPath !== path) return;
            this.preview = {
                status: "text",
                lines: page.text.length > 0 ? page.text.split("\n") : [],
                startLine: page.offset,
                eof: page.eof,
                version: page.version,
                bytes: page.bytes,
                diff: kind.renderer === "code" && !!kind.diff,
                loadingMore: false,
            };
        } catch (error) {
            if (isAbortError(error)) return;
            if (this.epoch !== epoch || this.currentPath !== path) return;
            this.preview = { status: "error", message: describeError(error) };
        }
    }

    async loadMore(): Promise<void> {
        const preview = this.preview;
        if (preview.status !== "text" || preview.eof || preview.loadingMore) {
            return;
        }
        const path = this.currentPath;
        const workspaceId = this.selectedWorkspaceId;
        if (!path || !workspaceId) return;
        preview.loadingMore = true;
        const epoch = this.epoch;
        try {
            const token = await auth.ensureFreshToken();
            const offset = preview.startLine + preview.lines.length;
            const page = await readFileText(token, workspaceId, {
                path,
                offset,
                limit: PAGE_LINES,
            });
            if (this.epoch !== epoch || this.currentPath !== path) return;
            const more = page.text.length > 0 ? page.text.split("\n") : [];
            preview.lines = [...preview.lines, ...more];
            preview.eof = page.eof;
        } catch {
            // keep what we have; the footer retry re-invokes loadMore
        } finally {
            if (this.epoch === epoch && this.preview === preview) {
                preview.loadingMore = false;
            }
        }
    }

    async loadDir(path: string): Promise<void> {
        if (!this.selectedWorkspaceId) return;
        const existing = this.dirs[path];
        if (existing?.loading) return;
        if (!existing) {
            this.dirs[path] = {
                path,
                entries: [],
                loading: true,
                loaded: false,
                error: null,
                truncated: false,
                incomplete: false,
                expanded: false,
            };
        } else {
            existing.loading = true;
            existing.error = null;
        }
        const epoch = this.epoch;
        const workspaceId = this.selectedWorkspaceId;
        try {
            const token = await auth.ensureFreshToken();
            const listing = await listFiles(token, workspaceId, {
                path: path || undefined,
                hidden: this.showHidden,
                respectIgnore: this.respectIgnore,
            });
            if (this.epoch !== epoch) return;
            const state = this.dirs[path];
            if (!state) return;
            state.entries = listing.entries;
            state.truncated = listing.truncated;
            state.incomplete = listing.incomplete;
            state.loaded = true;
        } catch (error) {
            if (isAbortError(error)) return;
            if (this.epoch !== epoch) return;
            const state = this.dirs[path];
            if (state) state.error = describeError(error);
        } finally {
            const state = this.dirs[path];
            if (state) state.loading = false;
        }
    }

    async toggleDir(path: string): Promise<void> {
        const state = this.dirs[path];
        if (!state) {
            await this.loadDir(path);
            const next = this.dirs[path];
            if (next) next.expanded = true;
            return;
        }
        state.expanded = !state.expanded;
        if (state.expanded && !state.loaded) await this.loadDir(path);
    }

    async search(query: string): Promise<void> {
        this.searchQuery = query;
        const trimmed = query.trim();
        if (!trimmed) {
            this.clearSearch();
            return;
        }
        if (!this.selectedWorkspaceId) return;
        this.searchLoading = true;
        this.searchError = null;
        const epoch = ++this.searchEpoch;
        const workspaceId = this.selectedWorkspaceId;
        try {
            const token = await auth.ensureFreshToken();
            const result = await searchFiles(token, workspaceId, {
                query: trimmed,
                includeHidden: this.showHidden,
            });
            if (epoch !== this.searchEpoch) return;
            this.searchMatches = result.matches;
            this.searchTruncated = result.truncated;
        } catch (error) {
            if (isAbortError(error)) return;
            if (epoch !== this.searchEpoch) return;
            this.searchError = describeError(error);
            this.searchMatches = [];
        } finally {
            if (epoch === this.searchEpoch) this.searchLoading = false;
        }
    }

    clearSearch(): void {
        this.searchEpoch += 1;
        this.searchQuery = "";
        this.searchMatches = [];
        this.searchError = null;
        this.searchTruncated = false;
        this.searchLoading = false;
    }

    async setHidden(value: boolean): Promise<void> {
        if (this.showHidden === value) return;
        this.showHidden = value;
        this.persistPrefs();
        await this.reloadRoot();
    }

    async setRespectIgnore(value: boolean): Promise<void> {
        if (this.respectIgnore === value) return;
        this.respectIgnore = value;
        this.persistPrefs();
        await this.reloadRoot();
    }

    /** Expand (and load) every ancestor directory of `path` so it is visible. */
    async revealDir(path: string): Promise<void> {
        if (!this.selectedWorkspaceId || !path) return;
        const parts = path.split("/").filter(Boolean);
        const prefixes: string[] = [""];
        let accumulated = "";
        for (const part of parts) {
            accumulated = accumulated ? `${accumulated}/${part}` : part;
            prefixes.push(accumulated);
        }
        for (const prefix of prefixes) {
            const state = this.dirs[prefix];
            if (!state || !state.loaded) await this.loadDir(prefix);
            const next = this.dirs[prefix];
            if (next) next.expanded = true;
        }
    }

    closeFile(): void {
        this.currentPath = null;
        this.currentLine = null;
        this.stat = null;
        this.preview = { status: "idle" };
        this.revokeObjectUrl();
    }

    close(): void {
        this.open = false;
    }

    reset(): void {
        this.epoch += 1;
        this.searchEpoch += 1;
        this.open = false;
        this.workspaces = [];
        this.workspacesLoading = false;
        this.workspacesError = null;
        this.selectedWorkspaceId = null;
        this.showHidden = false;
        this.respectIgnore = false;
        this.dirs = {};
        this.currentPath = null;
        this.currentLine = null;
        this.stat = null;
        this.preview = { status: "idle" };
        this.searchQuery = "";
        this.searchMatches = [];
        this.searchLoading = false;
        this.searchError = null;
        this.searchTruncated = false;
        this.revokeObjectUrl();
    }

    private async reloadRoot(): Promise<void> {
        this.epoch += 1;
        this.dirs = {};
        if (this.selectedWorkspaceId) await this.loadDir("");
    }

    private loadPrefs(workspaceId: string): void {
        this.showHidden = false;
        this.respectIgnore = false;
        try {
            const raw = localStorage.getItem(`${PREFS_KEY}.${workspaceId}`);
            if (!raw) return;
            const parsed = JSON.parse(raw) as {
                hidden?: boolean;
                respectIgnore?: boolean;
            };
            if (typeof parsed.hidden === "boolean")
                this.showHidden = parsed.hidden;
            if (typeof parsed.respectIgnore === "boolean") {
                this.respectIgnore = parsed.respectIgnore;
            }
        } catch {
            // private mode or corrupt prefs
        }
    }

    private persistPrefs(): void {
        if (!this.selectedWorkspaceId) return;
        try {
            localStorage.setItem(
                `${PREFS_KEY}.${this.selectedWorkspaceId}`,
                JSON.stringify({
                    hidden: this.showHidden,
                    respectIgnore: this.respectIgnore,
                }),
            );
        } catch {
            // private mode
        }
    }

    private revokeObjectUrl(): void {
        if (this.objectUrl) {
            URL.revokeObjectURL(this.objectUrl);
            this.objectUrl = null;
        }
    }
}

export const workspaceFiles = new WorkspaceFilesStore();
