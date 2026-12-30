import { apiJson } from "./http";
import type { ApprovalView } from "./types";

export const APPROVALS_PATH = "/api/v1/approvals";

export async function listPendingApprovals(
    token: string,
    signal?: AbortSignal,
): Promise<ApprovalView[]> {
    return apiJson<ApprovalView[]>(`${APPROVALS_PATH}/pending`, {
        token,
        signal,
    });
}

export async function decideApproval(
    token: string,
    id: string,
    outcome: "allowed-once" | "rejected",
    signal?: AbortSignal,
): Promise<ApprovalView> {
    return apiJson<ApprovalView>(`${APPROVALS_PATH}/${id}/decide`, {
        method: "POST",
        token,
        body: { outcome },
        signal,
    });
}
