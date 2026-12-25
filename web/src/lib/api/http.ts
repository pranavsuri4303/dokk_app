/** Fetch wrapper for the owned server API (same-origin proxy, never logs secrets). */

export class ApiError extends Error {
    readonly status: number;

    constructor(message: string, status: number) {
        super(message);
        this.name = "ApiError";
        this.status = status;
    }
}

export interface RequestOptions {
    method?: string;
    token?: string | null;
    body?: unknown;
    signal?: AbortSignal;
}

export function isAbortError(error: unknown): boolean {
    if (error instanceof DOMException) return error.name === "AbortError";
    return (
        typeof error === "object" &&
        error !== null &&
        (error as { name?: string }).name === "AbortError"
    );
}

export async function apiRequest(
    path: string,
    options: RequestOptions = {},
): Promise<Response> {
    const headers: Record<string, string> = {};
    if (options.token) headers.Authorization = `Bearer ${options.token}`;
    if (options.body !== undefined)
        headers["Content-Type"] = "application/json";
    let response: Response;
    try {
        response = await fetch(path, {
            method: options.method ?? "GET",
            headers,
            body:
                options.body !== undefined
                    ? JSON.stringify(options.body)
                    : undefined,
            signal: options.signal,
            credentials: "omit",
        });
    } catch (error) {
        if (isAbortError(error)) throw error;
        throw new ApiError(
            "Network error — could not reach the Dokk server.",
            0,
        );
    }
    if (!response.ok) throw await toApiError(response);
    return response;
}

export async function apiJson<T>(
    path: string,
    options: RequestOptions = {},
): Promise<T> {
    const response = await apiRequest(path, options);
    try {
        return (await response.json()) as T;
    } catch {
        throw new ApiError(
            "The server returned an invalid response.",
            response.status,
        );
    }
}

async function toApiError(response: Response): Promise<ApiError> {
    let detail = "";
    try {
        const text = await response.text();
        if (text) {
            try {
                const parsed = JSON.parse(text) as {
                    detail?: unknown;
                    error?: unknown;
                };
                // Owned server errors use {"error": ...}; FastAPI-style bodies use detail.
                if (typeof parsed.detail === "string") detail = parsed.detail;
                else if (typeof parsed.error === "string")
                    detail = parsed.error;
            } catch {
                // non-JSON error body
            }
        }
    } catch {
        // error body unavailable
    }
    const fallback =
        response.status === 401
            ? "Session expired or unauthorized."
            : `Request failed (${response.status}).`;
    return new ApiError(detail || fallback, response.status);
}

export function describeError(error: unknown): string {
    if (error instanceof ApiError) return error.message;
    if (error instanceof Error && error.message) return error.message;
    return "Something went wrong. Please try again.";
}
