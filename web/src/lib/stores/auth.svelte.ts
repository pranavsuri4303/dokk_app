import { ApiError, describeError } from "../api/http";
import {
    refreshSessionTokens,
    signIn as signInRequest,
    signUp as signUpRequest,
} from "../auth/authApi";
import type { AuthSession, SessionTokens, UserProfile } from "../api/types";

export type AuthStatus = "signedOut" | "signingIn" | "signedIn" | "expired";

/** Access tokens refresh 60s ahead of expiry (contract: absolute expires_at, never hardcoded). */
const REFRESH_LEAD_MS = 60_000;
const MIN_REFRESH_DELAY_MS = 1_000;
const REFRESH_RETRY_DELAY_MS = 10_000;

/**
 * Session store for the web SPA. Email/password sign-in returns a Bearer token
 * (rule 2 PKCE sessions are for native clients). Tokens live in memory only —
 * a reload means signing in again.
 */
class AuthStore {
    status = $state<AuthStatus>("signedOut");
    error = $state<string | null>(null);
    tokens = $state<SessionTokens | null>(null);
    user = $state<UserProfile | null>(null);

    private refreshTimer: ReturnType<typeof setTimeout> | null = null;
    private refreshing: Promise<SessionTokens> | null = null;
    private authAttempt = 0;
    private readonly rotatedListeners = new Set<(token: string) => void>();

    get accessToken(): string | null {
        return this.tokens?.accessToken ?? null;
    }

    async signIn(email: string, password: string): Promise<void> {
        await this.authenticate(() => signInRequest(email, password));
    }

    async signUp(email: string, name: string, password: string): Promise<void> {
        await this.authenticate(() => signUpRequest(email, name, password));
    }

    clearError(): void {
        this.error = null;
    }

    /** Refresh-due check + single-flight rotation; the returned token is current. */
    async ensureFreshToken(): Promise<string> {
        const tokens = this.tokens;
        if (!tokens) throw new ApiError("Not signed in.", 401);
        if (tokens.expiresAtMs - Date.now() <= REFRESH_LEAD_MS) {
            const fresh = await this.refreshNow();
            return fresh.accessToken;
        }
        return tokens.accessToken;
    }

    markExpired(
        message = "Your session has expired. Please sign in again.",
    ): void {
        this.authAttempt += 1;
        this.clearRefreshTimer();
        this.tokens = null;
        this.user = null;
        this.status = "expired";
        this.error = message;
    }

    signOut(): void {
        this.authAttempt += 1;
        this.clearRefreshTimer();
        this.tokens = null;
        this.user = null;
        this.error = null;
        this.status = "signedOut";
    }

    onTokenRotated(listener: (token: string) => void): () => void {
        this.rotatedListeners.add(listener);
        return () => {
            this.rotatedListeners.delete(listener);
        };
    }

    /** One attempt at a time; a late response from a superseded attempt is dropped. */
    private async authenticate(
        request: () => Promise<AuthSession>,
    ): Promise<void> {
        if (this.status === "signingIn") return;
        const attempt = ++this.authAttempt;
        this.error = null;
        this.status = "signingIn";
        try {
            const session = await request();
            if (attempt !== this.authAttempt) return;
            this.tokens = session.tokens;
            this.user = session.user;
            this.status = "signedIn";
            this.scheduleRefresh();
        } catch (error) {
            if (attempt !== this.authAttempt) return;
            this.tokens = null;
            this.user = null;
            this.status = "signedOut";
            this.error = describeError(error);
        }
    }

    private refreshNow(): Promise<SessionTokens> {
        if (this.refreshing) return this.refreshing;
        const current = this.tokens;
        if (!current)
            return Promise.reject(new ApiError("Not signed in.", 401));
        const task = (async () => {
            try {
                const fresh = await refreshSessionTokens(current);
                if (this.tokens !== null) {
                    this.tokens = fresh;
                    this.scheduleRefresh();
                    for (const listener of this.rotatedListeners) {
                        listener(fresh.accessToken);
                    }
                }
                return fresh;
            } catch (error) {
                if (error instanceof ApiError && error.status === 401) {
                    this.markExpired();
                } else {
                    this.error = describeError(error);
                    this.scheduleRetry();
                }
                throw error;
            } finally {
                this.refreshing = null;
            }
        })();
        this.refreshing = task;
        return task;
    }

    private scheduleRefresh(): void {
        this.clearRefreshTimer();
        const tokens = this.tokens;
        if (!tokens || this.status !== "signedIn") return;
        const delay = Math.max(
            MIN_REFRESH_DELAY_MS,
            tokens.expiresAtMs - Date.now() - REFRESH_LEAD_MS,
        );
        this.refreshTimer = setTimeout(() => {
            this.refreshTimer = null;
            void this.refreshNow().catch(() => undefined);
        }, delay);
    }

    private scheduleRetry(): void {
        this.clearRefreshTimer();
        this.refreshTimer = setTimeout(() => {
            this.refreshTimer = null;
            void this.refreshNow().catch(() => undefined);
        }, REFRESH_RETRY_DELAY_MS);
    }

    private clearRefreshTimer(): void {
        if (this.refreshTimer !== null) {
            clearTimeout(this.refreshTimer);
            this.refreshTimer = null;
        }
    }
}

export const auth = new AuthStore();
