export const GALLERY_USER_BUBBLE =
    "Make the thread feel like a dense IDE, not a marketing page.";

export const GALLERY_ASSISTANT_MARKDOWN = `Assistant replies sit on the canvas.

- User turns stay in a compact chip
- Tool rows stay quiet

\`\`\`ts
export const gallery = true;
\`\`\``;

export const GALLERY_THINK_REASONING = `Check the current bubble tokens.

Then match the 14/22 user type and 14/24 assistant canvas.`;

export const GALLERY_THINK_RUNNING = `Looking at the transcript flow.

The running row keeps the latest completed paragraph.`;

export const GALLERY_TOOL_SUMMARY = "search_docs · 3 hits";

export const GALLERY_TOOL_INPUT = "query: design tokens";

export const GALLERY_TOOL_OUTPUT = `Hits:
design/tokens.json
design/generated/tokens.css
web/src/lib/gallery/gallery.css`;

export const GALLERY_CITATION_SUMMARY = "tokens.json · semantic.dark";

export const GALLERY_CITATION_OUTPUT = `design/tokens.json
semantic.dark.surface
semantic.dark.onSurface`;

export const GALLERY_READ_LINES = [
    { number: 1, text: "{" },
    { number: 2, text: '  "spacing": {' },
    { number: 3, text: '    "xs": 4,' },
    { number: 4, text: '    "sm": 8,' },
    { number: 5, text: '    "md": 12,' },
    { number: 6, text: '    "lg": 16,' },
    { number: 7, text: '    "xl": 24' },
    { number: 8, text: "  }," },
    { number: 9, text: '  "radius": { "xl": 16 }' },
    { number: 10, text: "}" },
];

export const GALLERY_DIFF_LINES = [
    { kind: "path" as const, text: "gallery.ts" },
    { kind: "context" as const, text: 'export const theme = "zinc";' },
    { kind: "del" as const, text: 'export const density = "comfortable";' },
    { kind: "add" as const, text: 'export const density = "compact";' },
    { kind: "context" as const, text: "export const gallery = true;" },
];

export const GALLERY_SEARCH_FILES = [
    {
        path: "design/tokens.json",
        matches: [
            { lineNumber: 12, line: '"onSurfaceTertiary": "muted"' },
            { lineNumber: 48, line: '"chatBubble": { "radius": "xxl" }' },
        ],
    },
    {
        path: "web/src/lib/gallery/gallery.css",
        matches: [
            {
                lineNumber: 3,
                line: "background: var(--dokk-semantic-background);",
            },
        ],
    },
];

export const GALLERY_SEARCH_PATHS = [
    "web/src/lib/gallery/GalleryBubblesSection.svelte",
    "web/src/lib/gallery/GalleryToolsSection.svelte",
    "web/src/lib/gallery/GalleryKindCardsSection.svelte",
];

export const GALLERY_WEB_SOURCES = [
    {
        url: "https://example.com/dokk/tokens",
        title: "Dokk tokens",
        snippet: "Spacing, type, and component anatomy.",
    },
    {
        url: "https://example.com/dokk/gallery",
        title: "Gallery specimens",
        snippet: "Presentational fixtures for the design system.",
    },
];

export const GALLERY_TOOL_DETAILS = [
    {
        title: "search_docs",
        subtitle: "3 hits",
        description: "Matched token keys in the design source.",
        badge: { label: "done", tone: "success" as const },
        fields: [
            { label: "query", value: "chatBubble" },
            { label: "scope", value: "design/" },
        ],
    },
];

export const GALLERY_TERMINAL_SUCCESS = `On branch feat/web-design-system
nothing to commit, working tree clean`;

export const GALLERY_TERMINAL_STREAM = `Compiling dokk-web
checking molecules
`;

export const GALLERY_TERMINAL_FAIL = `error: gallery specimen failed
exit status 1`;

export const GALLERY_TERMINAL_SIGNAL = "process terminated";

export const GALLERY_TERMINAL_CAPPED = Array.from(
    { length: 20 },
    (_, index) => `line ${index + 1}`,
).join("\n");

export const GALLERY_TERMINAL_WRAP =
    "this-is-a-long-unbroken-command-argument-that-should-wrap-inside-the-tool-card-variant";

export const GALLERY_SIDEBAR_SCREEN = `$ dokk --help
owned server on :18080`;
