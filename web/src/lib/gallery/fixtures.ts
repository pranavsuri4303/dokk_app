import type { AppMessage, ApprovalView, ModelSummary } from "$lib/api/types";

export const GALLERY_SECTIONS = [
    {
        id: "buttons",
        label: "Buttons",
        keys: "button primary ghost loading",
    },
    {
        id: "icons",
        label: "Icons",
        keys: "icon iconbutton clickable ghost circle send",
    },
    { id: "fields", label: "Fields", keys: "input textarea select search" },
    {
        id: "choices",
        label: "Choices",
        keys: "checkbox switch toggle radio slider",
    },
    { id: "type", label: "Type", keys: "kbd code link label badge" },
    {
        id: "feedback",
        label: "Feedback",
        keys: "alert progress skeleton spinner avatar",
    },
    {
        id: "overlays",
        label: "Overlays",
        keys: "dialog dropdown tooltip tabs",
    },
    {
        id: "sidebar",
        label: "Sidebar",
        keys: "sidebar chats loading empty error skeleton",
    },
    {
        id: "chat",
        label: "Chat",
        keys: "composer stream loading chat view",
    },
    {
        id: "bubbles",
        label: "Bubbles",
        keys: "bubble user assistant markdown think shimmer back to bottom",
    },
    {
        id: "tools",
        label: "Tools",
        keys: "tool process row collapsed expanded in out fallback citation",
    },
    {
        id: "kinds",
        label: "Kind cards",
        keys: "read diff search web details tree exit terminal card",
    },
    {
        id: "terminal",
        label: "Terminal",
        keys: "terminal block running streaming success exit signal capped wrap",
    },
    {
        id: "sidebar-terminal",
        label: "Sidebar terminal",
        keys: "sidebar terminal empty status error chrome",
    },
    {
        id: "models",
        label: "Models",
        keys: "model picker llama mistral loading empty error search two-pane",
    },
    {
        id: "approvals",
        label: "Approvals",
        keys: "approval allow reject busy",
    },
    {
        id: "files",
        label: "Files",
        keys: "code viewer source diff empty loading",
    },
    {
        id: "settings",
        label: "Settings",
        keys: "settings appearance theme density shell",
    },
] as const;

export const BUTTON_VARIANTS = [
    "primary",
    "secondary",
    "ghost",
    "destructive",
] as const;

export const BUTTON_SIZES = ["xs", "sm", "md", "lg"] as const;

export const ICON_TONES = [
    "default",
    "muted",
    "accent",
    "danger",
    "success",
    "warning",
] as const;

export const ICON_SIZES = ["sm", "md", "lg", "xl"] as const;

export const BADGE_VARIANTS = [
    "default",
    "success",
    "warning",
    "danger",
    "info",
] as const;

export const SELECT_OPTIONS = [
    { value: "flash", label: "qwen3.8-flash" },
    { value: "max", label: "qwen4-max" },
    { value: "pro", label: "deepseek-v4-pro" },
];

export const RADIO_OPTIONS = [
    { value: "flash", label: "Fast" },
    { value: "max", label: "Heavy" },
    { value: "local", label: "Local", disabled: true },
];

export const GALLERY_SIDEBAR_CHATS = [
    {
        id: "gallery-chat-1",
        title: "Design review",
        updatedAtSec: 1_767_225_600,
    },
    { id: "gallery-chat-2", title: "Token audit", updatedAtSec: 1_767_139_200 },
    {
        id: "gallery-chat-3",
        title: "Sidebar chrome",
        updatedAtSec: 1_767_052_800,
    },
];

export const GALLERY_CHAT_MESSAGES: AppMessage[] = [
    {
        id: "gallery-msg-1",
        role: "user",
        content: "Make the thread feel like Grok.",
        timestampSec: 1_767_225_600,
        done: true,
    },
    {
        id: "gallery-msg-2",
        role: "assistant",
        content:
            "Assistant replies sit on the canvas. User turns stay in a compact chip.",
        timestampSec: 1_767_225_660,
        done: true,
    },
    {
        id: "gallery-msg-3",
        role: "tool",
        content: "search_docs · 3 hits",
        timestampSec: 1_767_225_670,
        done: true,
    },
    {
        id: "gallery-msg-4",
        role: "citation",
        content: "tokens.json · semantic.dark",
        timestampSec: 1_767_225_680,
        done: true,
    },
];

export const GALLERY_MODELS: ModelSummary[] = [
    { id: "ollama:llama3", name: "Llama 3" },
    { id: "ollama:mistral", name: "Mistral 7B" },
    { id: "ollama:qwen3.8-flash", name: "Qwen 3.8 Flash" },
    { id: "openai:gpt-4o", name: "GPT-4o" },
    { id: "openai:gpt-4o-mini", name: "GPT-4o mini" },
    { id: "anthropic:claude-opus", name: "Claude Opus" },
    { id: "anthropic:claude-sonnet", name: "Claude Sonnet" },
    { id: "demo:assistant", name: "Demo Assistant" },
    { id: "standalone", name: "Standalone Model" },
];

export const PENDING_APPROVAL: ApprovalView = {
    id: "gallery-approval-1",
    sessionId: "gallery-session",
    toolName: "run_command",
    subject: "git status --short",
    status: "pending",
    createdAt: "2026-01-01T00:00:00Z",
};

export const BUSY_APPROVAL: ApprovalView = {
    id: "gallery-approval-2",
    sessionId: "gallery-session",
    toolName: "write_file",
    subject: "notes/gallery.txt",
    status: "pending",
    createdAt: "2026-01-01T00:00:00Z",
};

export const SOURCE_PREVIEW_LINES = [
    "export function greet(name: string): string {",
    "  return `Hello, ${name}`;",
    "}",
    "",
    "export const gallery = true;",
    'export const theme = "zinc";',
];

export const DIFF_PREVIEW_LINES = [
    "diff --git a/gallery.ts b/gallery.ts",
    "index 1111111..2222222 100644",
    "--- a/gallery.ts",
    "+++ b/gallery.ts",
    "@@ -1,3 +1,3 @@",
    ' export const theme = "zinc";',
    '-export const density = "comfortable";',
    '+export const density = "compact";',
];

export const OVERLAY_MENU_ITEMS = [
    { id: "rename", label: "Rename" },
    { id: "pin", label: "Pin" },
    { id: "delete", label: "Delete" },
];

export const OVERLAY_TABS = [
    { value: "thread", label: "Thread" },
    { value: "sources", label: "Sources" },
    { value: "tools", label: "Tools" },
];
