declare global {
    /** Injected by vite.config.ts `define` — optional origin for the PKCE approval page. */
    const __DOKK_APPROVE_BASE__: string;
}

export {};
