import { ApiError, apiJson } from "../api/http";
import type {
    AuthResponse,
    AuthSession,
    SessionCredentials,
    SessionTokens,
    UserProfile,
} from "../api/types";
import { randomUuidV4 } from "../util/ids";

export const SIGNUP_PATH = "/api/v1/auths/signup";
export const SIGNIN_PATH = "/api/v1/auths/signin";
export const SESSION_REFRESH_PATH = "/api/v1/auths/sessions/refresh";
export const ME_PATH = "/api/v1/auths/me";

/** Convert wire credentials (expiry in Unix SECONDS) to SessionTokens (expiry in ms). */
function tokensFromWire(
    token: string | null | undefined,
    expiresAt: number,
    refreshToken: string | null | undefined,
    previous?: SessionTokens,
): SessionTokens {
    if (typeof token !== "string" || token.length === 0) {
        throw new ApiError("The server did not issue an access token.", 0);
    }
    const expiresAtMs = Number(expiresAt) * 1000;
    if (!Number.isFinite(expiresAtMs)) {
        throw new ApiError("The server returned an invalid token expiry.", 0);
    }
    return {
        accessToken: token,
        // Preserve the previous refresh token if a response ever omits one.
        refreshToken: refreshToken || previous?.refreshToken || null,
        expiresAtMs,
    };
}

export function normalizeCredentials(
    raw: SessionCredentials,
    previous?: SessionTokens,
): SessionTokens {
    return tokensFromWire(
        raw.token,
        raw.expires_at,
        raw.refresh_token,
        previous,
    );
}

export function normalizeAuthResponse(raw: AuthResponse): AuthSession {
    return {
        tokens: tokensFromWire(raw.token, raw.expires_at, raw.refresh_token),
        user: {
            id: raw.id,
            email: raw.email,
            name: raw.name,
            role: raw.role,
            profile_image_url: raw.profile_image_url ?? null,
        },
    };
}

export async function signIn(
    email: string,
    password: string,
): Promise<AuthSession> {
    const raw = await apiJson<AuthResponse>(SIGNIN_PATH, {
        method: "POST",
        body: { email, password },
    });
    return normalizeAuthResponse(raw);
}

export async function signUp(
    email: string,
    name: string,
    password: string,
): Promise<AuthSession> {
    const raw = await apiJson<AuthResponse>(SIGNUP_PATH, {
        method: "POST",
        body: { email, name, password },
    });
    return normalizeAuthResponse(raw);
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
