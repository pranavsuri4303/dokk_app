import { ApiError, describeError } from "../api/http";
import {
    beginPkceSignIn,
    completePkceSignIn,
    getMe,
    refreshSessionTokens,
} from "../auth/authApi";
import type { SessionTokens, UserProfile } from "../api/types";

export type AuthStatus = "signedOut" | "signingIn" | "signedIn" | "expired";

/** Access tokens refresh 60s ahead of expiry (contract: absolute expires_at, never hardcoded). */
const REFRESH_LEAD_MS = 60_000;
const MIN_REFRESH_DELAY_MS = 1_000;
const REFRESH_RETRY_DELAY_MS = 10_000;

/**
 * Session store. Tokens live in memory only (documented v1 choice — no token
 * material in localStorage; a reload means re-running PKCE). Only the one-shot
 * pending PKCE verifier is kept in sessionStorage across the loopback redirect.
 */
class AuthStore {
    status = $state<AuthStatus>("signedOut");
    error = $state<string | null>(null);
    tokens = $state<SessionTokens | null>(null);
    user = $state<UserProfile | null>(null);

    private refreshTimer: ReturnType<typeof setTimeout> | null = null;
    private refreshing: Promise<SessionTokens> | null = null;
    private readonly rotatedListeners = new Set<(token: string) => void>();

    get accessToken(): string | null {
        return this.tokens?.accessToken ?? null;
    }

    async startSignIn(): Promise<void> {
        this.error = null;
        this.status = "signingIn";
        try {
            const { approveUrl } = await beginPkceSignIn(window.location);
            window.location.assign(approveUrl);
        } catch (error) {
            this.status = "signedOut";
            this.error = describeError(error);
        }
    }

    /** Handles the /callback redirect params; returns true on success. */
    async completeSignIn(search: string): Promise<boolean> {
        this.status = "signingIn";
        this.error = null;
        try {
            const tokens = await completePkceSignIn(
                new URLSearchParams(search),
            );
            this.tokens = tokens;
            this.status = "signedIn";
            this.scheduleRefresh();
            void this.loadProfile();
            return true;
        } catch (error) {
            this.tokens = null;
            this.status = "signedOut";
            this.error = describeError(error);
            return false;
        }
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
        this.clearRefreshTimer();
        this.tokens = null;
        this.user = null;
        this.status = "expired";
        this.error = message;
    }

    signOut(): void {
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
                    // Rule 2: wipe tokens and re-run PKCE; never fall back to an API key.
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

    private async loadProfile(): Promise<void> {
        try {
            const token = await this.ensureFreshToken();
            this.user = await getMe(token);
        } catch {
            // profile is optional in the shell
        }
    }
}

export const auth = new AuthStore();
