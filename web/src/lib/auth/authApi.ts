import { ApiError, apiJson } from "../api/http";
import type {
    SessionCredentials,
    SessionRequestPayload,
    SessionRequestResponse,
    SessionTokens,
    UserProfile,
} from "../api/types";
import {
    clearPendingPkce,
    generateCodeVerifier,
    generateState,
    isValidCodeChallenge,
    isValidState,
    loadPendingPkce,
    loopbackRedirectUri,
    randomUuidV4,
    s256Challenge,
    savePendingPkce,
    SESSION_REQUEST_NAME,
} from "./pkce";

export const SESSION_REQUESTS_PATH = "/api/v1/auths/sessions/requests";
export const SESSION_EXCHANGE_PATH = "/api/v1/auths/sessions/exchange";
export const SESSION_REFRESH_PATH = "/api/v1/auths/sessions/refresh";
export const ME_PATH = "/api/v1/auths/me";

/** Convert wire credentials (expiry in Unix SECONDS) to SessionTokens (expiry in ms). */
export function normalizeCredentials(
    raw: SessionCredentials,
    previous?: SessionTokens,
    fallbackSessionId?: string,
): SessionTokens {
    if (typeof raw.token !== "string" || raw.token.length === 0) {
        throw new ApiError("The server did not issue an access token.", 0);
    }
    const expiresAtMs = Number(raw.expires_at) * 1000;
    if (!Number.isFinite(expiresAtMs)) {
        throw new ApiError("The server returned an invalid token expiry.", 0);
    }
    const refreshExpiresAtMs = Number(raw.refresh_expires_at) * 1000;
    return {
        sessionId:
            raw.session_id || previous?.sessionId || fallbackSessionId || "",
        accessToken: raw.token,
        // Preserve the previous refresh token if a response ever omits one.
        refreshToken: raw.refresh_token || previous?.refreshToken || null,
        expiresAtMs,
        refreshExpiresAtMs:
            Number.isFinite(refreshExpiresAtMs) && refreshExpiresAtMs > 0
                ? refreshExpiresAtMs
                : (previous?.refreshExpiresAtMs ?? 0),
    };
}

export function sessionApproveUrl(sessionId: string): string {
    const base =
        typeof __DOKK_APPROVE_BASE__ === "string"
            ? __DOKK_APPROVE_BASE__.replace(/\/+$/, "")
            : "";
    return `${base}/auth/sessions/${encodeURIComponent(sessionId)}`;
}

export async function beginPkceSignIn(
    location: Pick<Location, "protocol" | "hostname" | "port">,
): Promise<{ approveUrl: string }> {
    const redirectUri = loopbackRedirectUri(location);
    const verifier = generateCodeVerifier();
    const state = generateState();
    const codeChallenge = await s256Challenge(verifier);
    if (!isValidState(state) || !isValidCodeChallenge(codeChallenge)) {
        throw new ApiError("Could not build a valid PKCE challenge.", 0);
    }
    const payload: SessionRequestPayload = {
        name: SESSION_REQUEST_NAME,
        redirect_uri: redirectUri,
        state,
        code_challenge: codeChallenge,
    };
    const response = await apiJson<SessionRequestResponse>(
        SESSION_REQUESTS_PATH,
        {
            method: "POST",
            body: payload,
        },
    );
    if (!response.session_id) {
        throw new ApiError("The server did not return a session id.", 0);
    }
    savePendingPkce({
        state,
        verifier,
        sessionId: response.session_id,
        redirectUri,
    });
    return { approveUrl: sessionApproveUrl(response.session_id) };
}

export async function completePkceSignIn(
    params: URLSearchParams,
): Promise<SessionTokens> {
    const pending = loadPendingPkce();
    clearPendingPkce(); // single-use regardless of outcome
    if (!pending) {
        throw new ApiError(
            "No pending sign-in request was found. Start sign-in again.",
            0,
        );
    }
    const error = params.get("error");
    if (error) {
        throw new ApiError(
            error === "access_denied"
                ? "Sign-in was denied in the browser."
                : `Sign-in failed: ${error}`,
            0,
        );
    }
    const code = params.get("code");
    const state = params.get("state");
    if (!code || !state) {
        throw new ApiError(
            "The sign-in callback was missing its code or state.",
            0,
        );
    }
    if (state !== pending.state) {
        throw new ApiError("Sign-in state mismatch. Start sign-in again.", 0);
    }
    const raw = await apiJson<SessionCredentials>(SESSION_EXCHANGE_PATH, {
        method: "POST",
        body: {
            session_id: pending.sessionId,
            code,
            code_verifier: pending.verifier,
            redirect_uri: pending.redirectUri,
        },
    });
    return normalizeCredentials(raw, undefined, pending.sessionId);
}

/**
 * Rotate the session. A fresh request_id is generated once per logical
 * rotation and reused on the network/5xx retry (contract x-dokk-idempotency).
 */
export async function refreshSessionTokens(
    current: SessionTokens,
): Promise<SessionTokens> {
    const refreshToken = current.refreshToken;
    if (!refreshToken) {
        throw new ApiError(
            "Your session has expired. Please sign in again.",
            401,
        );
    }
    const requestId = randomUuidV4();
    const attempt = () =>
        apiJson<SessionCredentials>(SESSION_REFRESH_PATH, {
            method: "POST",
            body: { refresh_token: refreshToken, request_id: requestId },
        });
    let raw: SessionCredentials;
    try {
        raw = await attempt();
    } catch (error) {
        if (
            error instanceof ApiError &&
            (error.status === 0 || error.status >= 500)
        ) {
            raw = await attempt();
        } else {
            throw error;
        }
    }
    return normalizeCredentials(raw, current);
}

export async function getMe(
    token: string,
    signal?: AbortSignal,
): Promise<UserProfile> {
    return apiJson<UserProfile>(ME_PATH, { token, signal });
}
