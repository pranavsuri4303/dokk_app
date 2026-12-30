/**
 * Pure helpers for the Files panel: renderer classification, path basename/
 * dirname, and the conservative file-path token parser used for U18 file links.
 */

export type FileRenderer =
    "markdown" | "code" | "table" | "image" | "pdf" | "text" | "unsupported";

export interface FileKind {
    renderer: FileRenderer;
    extension: string;
    /** `.diff`/`.patch` → line-level add/remove styling. */
    diff?: boolean;
    /** CSV/TSV field delimiter. */
    tableDelimiter?: string;
    /** Human message for `unsupported`. */
    message?: string;
}

const CODE_EXTENSIONS = new Set([
    "ts",
    "tsx",
    "js",
    "jsx",
    "mjs",
    "cjs",
    "svelte",
    "vue",
    "rs",
    "go",
    "py",
    "pyi",
    "rb",
    "java",
    "c",
    "h",
    "cpp",
    "cc",
    "hpp",
    "cs",
    "swift",
    "kt",
    "kts",
    "scala",
    "sh",
    "bash",
    "zsh",
    "fish",
    "json",
    "jsonc",
    "yaml",
    "yml",
    "toml",
    "ini",
    "cfg",
    "conf",
    "xml",
    "css",
    "scss",
    "sass",
    "less",
    "sql",
    "graphql",
    "gql",
    "proto",
    "mdx",
    "tf",
    "hcl",
    "php",
    "pl",
    "lua",
    "r",
    "ex",
    "exs",
    "d",
    "nim",
    "zig",
    "lock",
    "gradle",
    "properties",
    "dockerfile",
    "makefile",
    "env",
    "gitignore",
]);

const MARKDOWN_EXTENSIONS = new Set(["md", "markdown", "mdown"]);

const IMAGE_EXTENSIONS = new Set([
    "png",
    "jpg",
    "jpeg",
    "gif",
    "webp",
    "svg",
    "avif",
    "bmp",
    "ico",
]);

const TABLE_EXTENSIONS = new Set(["csv", "tsv"]);

const DIFF_EXTENSIONS = new Set(["diff", "patch"]);

/** Office/archive/binary formats deferred this cut. */
const UNSUPPORTED_EXTENSIONS = new Set([
    "doc",
    "docx",
    "xls",
    "xlsx",
    "ppt",
    "pptx",
    "odt",
    "ods",
    "odp",
    "rtf",
    "pages",
    "numbers",
    "key",
    "ipynb",
    "zip",
    "tar",
    "gz",
    "tgz",
    "7z",
    "rar",
    "bin",
    "exe",
    "dll",
    "so",
    "dylib",
    "o",
    "a",
    "class",
    "jar",
    "war",
    "wasm",
]);

export function basename(path: string): string {
    const parts = path.split("/");
    return parts[parts.length - 1] || path;
}

export function dirname(path: string): string {
    const index = path.lastIndexOf("/");
    return index < 0 ? "" : path.slice(0, index);
}

export function extensionOf(path: string): string {
    const base = basename(path);
    const index = base.lastIndexOf(".");
    if (index <= 0 || index === base.length - 1) return "";
    return base.slice(index + 1).toLowerCase();
}

export function classifyFile(path: string): FileKind {
    const extension = extensionOf(path);
    if (DIFF_EXTENSIONS.has(extension)) {
        return { renderer: "code", extension, diff: true };
    }
    if (MARKDOWN_EXTENSIONS.has(extension)) {
        return { renderer: "markdown", extension };
    }
    if (IMAGE_EXTENSIONS.has(extension)) {
        return { renderer: "image", extension };
    }
    if (extension === "pdf") {
        return { renderer: "pdf", extension };
    }
    if (extension === "csv" || extension === "tsv") {
        return {
            renderer: "table",
            extension,
            tableDelimiter: extension === "csv" ? "," : "\t",
        };
    }
    if (UNSUPPORTED_EXTENSIONS.has(extension)) {
        return {
            renderer: "unsupported",
            extension,
            message: "Preview is not available for this file type yet.",
        };
    }
    if (CODE_EXTENSIONS.has(extension)) {
        return { renderer: "code", extension };
    }
    return { renderer: "text", extension };
}

const IMAGE_MIME: Record<string, string> = {
    png: "image/png",
    jpg: "image/jpeg",
    jpeg: "image/jpeg",
    gif: "image/gif",
    webp: "image/webp",
    svg: "image/svg+xml",
    avif: "image/avif",
    bmp: "image/bmp",
    ico: "image/x-icon",
};

/** Blob MIME for image/PDF previews (raw bytes come back as octet-stream). */
export function mimeFor(renderer: FileRenderer, extension: string): string {
    if (renderer === "pdf") return "application/pdf";
    return IMAGE_MIME[extension] ?? "application/octet-stream";
}

export interface PathSegment {
    type: "text" | "link";
    text: string;
    path?: string;
    line?: number | null;
}

const EXTENSION_ALTERNATION =
    "tsx?|jsx?|mjs|cjs|svelte|vue|rs|go|pyi?|rb|java|c|cpp|cc|hpp|h|cs|swift|" +
    "kts?|scala|sh|bash|zsh|fish|jsonc?|ya?ml|toml|ini|cfg|conf|xml|css|scss|sass|" +
    "less|sql|graphql|gql|proto|mdx|tf|hcl|php|pl|lua|r|exs?|d|nim|zig|" +
    "md|markdown|mdown|txt|log|lock|env|gitignore|gradle|properties|" +
    "svg|png|jpe?g|gif|webp|avif|bmp|ico|pdf|csv|tsv|diff|patch|" +
    "dockerfile|makefile|toml|yaml|yml";

const TOKEN_RE = new RegExp(
    `^((?:\\.{1,2}\\/|[\\w@.-]+\\/)[\\w@./+-]*\\.(?:${EXTENSION_ALTERNATION}))(?::(\\d+))?$`,
);

/**
 * Split a message string into text runs and conservative file-path tokens.
 * A token links only when it has a `/` (or a leading `./`) and a known
 * extension, with no whitespace. User-visible URLs and prose are left alone.
 */
export function parseFileTokens(text: string): PathSegment[] {
    const segments: PathSegment[] = [];
    const matcher = /(\s+)/g;
    let last = 0;
    let match: RegExpExecArray | null;
    while ((match = matcher.exec(text))) {
        pushToken(segments, text.slice(last, match.index));
        segments.push({ type: "text", text: match[0] });
        last = matcher.lastIndex;
    }
    pushToken(segments, text.slice(last));
    return segments;
}

function pushToken(segments: PathSegment[], token: string): void {
    if (!token) return;
    const stripped = token.replace(/[),;!?\]}>"']+$/g, "").replace(/\.+$/g, "");
    const match = stripped.match(TOKEN_RE);
    if (match) {
        segments.push({
            type: "link",
            text: token,
            path: match[1],
            line: match[2] ? Number.parseInt(match[2], 10) : null,
        });
        return;
    }
    segments.push({ type: "text", text: token });
}
