import { decideApproval, listPendingApprovals } from "../api/approvalsApi";
import type { ApprovalView } from "../api/types";
import type { RealtimeEvent } from "../api/realtimeDecode";
import { auth } from "./auth.svelte";
import { realtime } from "./realtime.svelte";

class ApprovalStore {
    pending = $state<ApprovalView[]>([]);
    decidingId = $state<string | null>(null);
    error = $state<string | null>(null);

    constructor() {
        realtime.subscribe((event) => this.handleRealtime(event));
    }

    private handleRealtime(event: RealtimeEvent): void {
        if (event.type === "approvalRequest") {
            const notice = event.approval;
            if (this.pending.some((a) => a.id === notice.id)) return;
            this.pending = [
                ...this.pending,
                {
                    id: notice.id,
                    sessionId: notice.sessionId,
                    toolName: notice.toolName,
                    subject: notice.subject,
                    status: notice.status as ApprovalView["status"],
                    createdAt: new Date().toISOString(),
                    expiresAt: null,
                },
            ];
        } else if (event.type === "approvalDecided") {
            this.pending = this.pending.filter((a) => a.id !== event.id);
        }
    }

    async load(): Promise<void> {
        try {
            const token = await auth.ensureFreshToken();
            this.pending = await listPendingApprovals(token);
            this.error = null;
        } catch (err) {
            this.error =
                err instanceof Error
                    ? err.message
                    : "Failed to load approvals.";
        }
    }

    async decide(
        id: string,
        outcome: "allowed-once" | "rejected",
    ): Promise<void> {
        if (this.decidingId) return;
        this.decidingId = id;
        this.error = null;
        try {
            const token = await auth.ensureFreshToken();
            await decideApproval(token, id, outcome);
            this.pending = this.pending.filter((a) => a.id !== id);
        } catch (err) {
            this.error =
                err instanceof Error
                    ? err.message
                    : "Approval decision failed.";
        } finally {
            this.decidingId = null;
        }
    }

    reset(): void {
        this.pending = [];
        this.decidingId = null;
        this.error = null;
    }
}

export const approvals = new ApprovalStore();
