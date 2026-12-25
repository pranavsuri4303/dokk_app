/**
 * PKCE S256 primitives (contract rule 2). The web shell is itself served on
 * loopback, so its Spring/Kit /callback route is the loopback redirect target.
 */

export const PENDING_STORAGE_KEY = "dokk.pkce.pending";
export const SESSION_REQUEST_NAME = "Dokk Web";

const VERIFIER_CHARSET =
    "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~";
const STATE_RE = /^[A-Za-z0-9_-]+$/;
const CHALLENGE_RE = /^[A-Za-z0-9_-]+$/;
const VERIFIER_RE = /^[A-Za-z0-9._~-]+$/;

export const VERIFIER_MIN_LENGTH = 43;
export const VERIFIER_MAX_LENGTH = 128;
export const VERIFIER_LENGTH = 64;
export const STATE_BYTES = 32;
export const STATE_MIN_LENGTH = 32;
export const STATE_MAX_LENGTH = 256;
export const CODE_CHALLENGE_LENGTH = 43;

export interface PendingPkce {
    state: string;
    verifier: string;
    sessionId: string;
    redirectUri: string;
}

export function randomBytes(length: number): Uint8Array {
    const bytes = new Uint8Array(length);
    crypto.getRandomValues(bytes);
    return bytes;
}

export function base64UrlNoPad(bytes: Uint8Array): string {
    let binary = "";
    for (const byte of bytes) binary += String.fromCharCode(byte);
    return btoa(binary)
        .replace(/\+/g, "-")
        .replace(/\//g, "_")
        .replace(/=+$/, "");
}

export function generateCodeVerifier(): string {
    const bytes = randomBytes(VERIFIER_LENGTH);
    let verifier = "";
    for (const byte of bytes)
        verifier += VERIFIER_CHARSET[byte % VERIFIER_CHARSET.length];
    return verifier;
}

/** 43 chars of [A-Za-z0-9_-] — within the contract's 32-256 state rule. */
export function generateState(): string {
    return base64UrlNoPad(randomBytes(STATE_BYTES));
}

export async function s256Challenge(verifier: string): Promise<string> {
    const digest = await crypto.subtle.digest(
        "SHA-256",
        new TextEncoder().encode(verifier),
    );
    return base64UrlNoPad(new Uint8Array(digest));
}

export function isValidCodeVerifier(value: string): boolean {
    return (
        value.length >= VERIFIER_MIN_LENGTH &&
        value.length <= VERIFIER_MAX_LENGTH &&
        VERIFIER_RE.test(value)
    );
}

export function isValidState(value: string): boolean {
    return (
        value.length >= STATE_MIN_LENGTH &&
        value.length <= STATE_MAX_LENGTH &&
        STATE_RE.test(value)
    );
}

export function isValidCodeChallenge(value: string): boolean {
    return value.length === CODE_CHALLENGE_LENGTH && CHALLENGE_RE.test(value);
}

export function randomUuidV4(): string {
    if (typeof crypto.randomUUID === "function") return crypto.randomUUID();
    const bytes = randomBytes(16);
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    const hex = Array.from(bytes, (byte) =>
        byte.toString(16).padStart(2, "0"),
    ).join("");
    return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`;
}

/**
 * The server only accepts http://127.0.0.1:<port>/[path] redirect URIs
 * (vendor sessions.py:53-71), so the web shell must be served over loopback http.
 */
export function loopbackRedirectUri(
    location: Pick<Location, "protocol" | "hostname" | "port">,
): string {
    const isLoopback =
        location.hostname === "127.0.0.1" || location.hostname === "localhost";
    if (location.protocol !== "http:" || !isLoopback || !location.port) {
        throw new Error(
            "Dokk must be served at http://127.0.0.1:<port> — the server only accepts loopback PKCE callbacks.",
        );
    }
    return `http://127.0.0.1:${location.port}/callback`;
}

export function savePendingPkce(pending: PendingPkce): void {
    try {
        sessionStorage.setItem(PENDING_STORAGE_KEY, JSON.stringify(pending));
    } catch {
        // sessionStorage unavailable (private mode) — the flow will ask to restart.
    }
}

export function loadPendingPkce(): PendingPkce | null {
    try {
        const raw = sessionStorage.getItem(PENDING_STORAGE_KEY);
        if (!raw) return null;
        const parsed = JSON.parse(raw) as Partial<PendingPkce>;
        if (
            typeof parsed.state === "string" &&
            typeof parsed.verifier === "string" &&
            typeof parsed.sessionId === "string" &&
            typeof parsed.redirectUri === "string"
        ) {
            return {
                state: parsed.state,
                verifier: parsed.verifier,
                sessionId: parsed.sessionId,
                redirectUri: parsed.redirectUri,
            };
        }
    } catch {
        // corrupt or unavailable storage
    }
    return null;
}

export function clearPendingPkce(): void {
    try {
        sessionStorage.removeItem(PENDING_STORAGE_KEY);
    } catch {
        // storage unavailable
    }
}
