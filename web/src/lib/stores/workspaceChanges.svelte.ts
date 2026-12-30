import { describeError, isAbortError } from "../api/http";
import { listChanges, readDiff } from "../api/workspaceChangesApi";
import type { WorkspaceChangeDiff, WorkspaceChanges } from "../api/types";
import { auth } from "./auth.svelte";
import { workspaceFiles } from "./workspaceFiles.svelte";

/** Diff tab state: the changed-file list plus the selected file's unified diff. */
class WorkspaceChangesStore {
    changes = $state<WorkspaceChanges | null>(null);
    loading = $state(false);
    error = $state<string | null>(null);

    selectedPath = $state<string | null>(null);
    diff = $state<WorkspaceChangeDiff | null>(null);
    diffLoading = $state(false);
    diffError = $state<string | null>(null);

    includeUntracked = $state(true);

    private epoch = 0;
    private diffEpoch = 0;

    /** Reload the changed-file list for the Files panel's selected workspace. */
    async refresh(): Promise<void> {
        const workspaceId = workspaceFiles.selectedWorkspaceId;
        if (!workspaceId) return;
        this.loading = true;
        this.error = null;
        const epoch = ++this.epoch;
        try {
            const token = await auth.ensureFreshToken();
            const changes = await listChanges(token, workspaceId, {
                includeUntracked: this.includeUntracked,
            });
            if (epoch !== this.epoch) return;
            this.changes = changes;
        } catch (error) {
            if (isAbortError(error)) return;
            if (epoch !== this.epoch) return;
            this.error = describeError(error);
            this.changes = null;
        } finally {
            if (epoch === this.epoch) this.loading = false;
        }
    }

    /** Load the unified diff for one changed file. */
    async openDiff(path: string): Promise<void> {
        const workspaceId = workspaceFiles.selectedWorkspaceId;
        if (!workspaceId) return;
        this.selectedPath = path;
        this.diff = null;
        this.diffLoading = true;
        this.diffError = null;
        const epoch = ++this.diffEpoch;
        try {
            const token = await auth.ensureFreshToken();
            const diff = await readDiff(token, workspaceId, { path });
            if (epoch !== this.diffEpoch) return;
            this.diff = diff;
        } catch (error) {
            if (isAbortError(error)) return;
            if (epoch !== this.diffEpoch) return;
            this.diffError = describeError(error);
        } finally {
            if (epoch === this.diffEpoch) this.diffLoading = false;
        }
    }

    closeDiff(): void {
        this.diffEpoch += 1;
        this.selectedPath = null;
        this.diff = null;
        this.diffError = null;
        this.diffLoading = false;
    }

    async setIncludeUntracked(value: boolean): Promise<void> {
        if (this.includeUntracked === value) return;
        this.includeUntracked = value;
        await this.refresh();
    }

    reset(): void {
        this.epoch += 1;
        this.diffEpoch += 1;
        this.changes = null;
        this.loading = false;
        this.error = null;
        this.selectedPath = null;
        this.diff = null;
        this.diffLoading = false;
        this.diffError = null;
    }
}

export const workspaceChanges = new WorkspaceChangesStore();
