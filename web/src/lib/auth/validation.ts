/** Inline form validation mirroring the server's signup/signin rules. */

export const PASSWORD_MIN_LENGTH = 8;

/** Mirrors `valid_email` in crates/dokk-server auth/account.rs. */
export function isValidEmail(value: string): boolean {
    if (/\s/.test(value)) return false;
    const parts = value.split("@");
    if (parts.length !== 2) return false;
    const [local, domain] = parts;
    if (!local || !domain) return false;
    if (domain === "localhost") return true;
    return (
        domain.includes(".") &&
        !domain.startsWith(".") &&
        !domain.endsWith(".") &&
        !domain.includes("..")
    );
}

export function emailFieldError(value: string): string | null {
    const trimmed = value.trim();
    if (!trimmed) return "Enter your email address.";
    return isValidEmail(trimmed) ? null : "Enter a valid email address.";
}

export function signInPasswordError(value: string): string | null {
    return value ? null : "Enter your password.";
}

export function signUpNameError(value: string): string | null {
    return value.trim() ? null : "Enter your name.";
}

export function signUpPasswordError(value: string): string | null {
    if (!value) return "Choose a password.";
    // Count code points like the server's `chars().count()`.
    return Array.from(value).length >= PASSWORD_MIN_LENGTH
        ? null
        : `Password must be at least ${PASSWORD_MIN_LENGTH} characters.`;
}
