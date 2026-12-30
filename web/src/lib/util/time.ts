/**
 * Compact relative-time labels for the chat list. `sec` is Unix SECONDS (the
 * chat list contract); `nowMs` defaults to the current wall clock.
 */
export function relativeTime(sec: number, nowMs: number = Date.now()): string {
    const seconds = nowMs / 1000 - sec;
    if (seconds < 60) return "now";
    const minutes = Math.floor(seconds / 60);
    if (minutes < 60) return `${minutes}m`;
    const hours = Math.floor(minutes / 60);
    if (hours < 24) return `${hours}h`;
    const days = Math.floor(hours / 24);
    if (days < 7) return `${days}d`;
    const weeks = Math.floor(days / 7);
    if (weeks < 5) return `${weeks}w`;
    return new Date(sec * 1000).toLocaleDateString(undefined, {
        month: "short",
        day: "numeric",
    });
}
