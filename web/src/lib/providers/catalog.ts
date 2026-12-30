/**
 * Provider presets for the per-user "Providers" settings panel.
 *
 * Dokk is model-agnostic: a connection is either an OpenAI-compatible endpoint
 * (`kind: "openai"`, any base URL + optional API key) or a local Ollama server
 * (`kind: "ollama"`). Presets only pre-fill the base URL and copy; the user can
 * always choose "Custom OpenAI-compatible" and type any URL.
 */

export type ProviderKind = "openai" | "ollama";

export interface ProviderPreset {
    id: string;
    label: string;
    kind: ProviderKind;
    /** Default base URL (the OpenAI-compatible root ending in /v1 or similar). */
    baseUrl: string;
    /** Short hint shown under the fields. */
    hint: string;
    docsUrl?: string;
    /** Whether an API key is normally required (Ollama/LM Studio usually none). */
    keyOptional?: boolean;
}

export const PROVIDER_PRESETS: ProviderPreset[] = [
    {
        id: "openai",
        label: "OpenAI",
        kind: "openai",
        baseUrl: "https://api.openai.com/v1",
        hint: "GPT models via OpenAI's OpenAI-compatible API.",
        docsUrl: "https://platform.openai.com/api-keys",
    },
    {
        id: "deepseek",
        label: "DeepSeek",
        kind: "openai",
        baseUrl: "https://api.deepseek.com/v1",
        hint: "DeepSeek Chat / Reasoner models.",
        docsUrl: "https://platform.deepseek.com/api_keys",
    },
    {
        id: "alibaba-maas",
        label: "Alibaba Model Studio (token-plan)",
        kind: "openai",
        baseUrl:
            "https://token-plan.ap-southeast-1.maas.aliyuncs.com/compatible-mode/v1",
        hint: "Alibaba Cloud Model Studio OpenAI-compatible mode (DeepSeek/GLM/Qwen).",
        docsUrl: "https://www.alibabacloud.com/help/en/model-studio",
    },
    {
        id: "alibaba-dashscope",
        label: "Alibaba DashScope (intl)",
        kind: "openai",
        baseUrl: "https://dashscope-intl.aliyuncs.com/compatible-mode/v1",
        hint: "DashScope international OpenAI-compatible endpoint.",
        docsUrl: "https://www.alibabacloud.com/help/en/model-studio",
    },
    {
        id: "openrouter",
        label: "OpenRouter",
        kind: "openai",
        baseUrl: "https://openrouter.ai/api/v1",
        hint: "One key for many hosted models.",
        docsUrl: "https://openrouter.ai/keys",
    },
    {
        id: "groq",
        label: "Groq",
        kind: "openai",
        baseUrl: "https://api.groq.com/openai/v1",
        hint: "Fast hosted Llama/Qwen/Mixtral inference.",
        docsUrl: "https://console.groq.com/keys",
    },
    {
        id: "together",
        label: "Together AI",
        kind: "openai",
        baseUrl: "https://api.together.xyz/v1",
        hint: "Open-weight models hosted by Together.",
        docsUrl: "https://api.together.ai/settings/api-keys",
    },
    {
        id: "fireworks",
        label: "Fireworks AI",
        kind: "openai",
        baseUrl: "https://api.fireworks.ai/inference/v1",
        hint: "Fast open-weight inference (Fireworks).",
        docsUrl: "https://fireworks.ai/account/api-keys",
    },
    {
        id: "mistral",
        label: "Mistral AI",
        kind: "openai",
        baseUrl: "https://api.mistral.ai/v1",
        hint: "Mistral / Codestral models.",
        docsUrl: "https://console.mistral.ai/api-keys",
    },
    {
        id: "xai",
        label: "xAI (Grok)",
        kind: "openai",
        baseUrl: "https://api.x.ai/v1",
        hint: "Grok models via xAI's OpenAI-compatible API.",
        docsUrl: "https://console.x.ai",
    },
    {
        id: "gemini",
        label: "Google Gemini (OpenAI compat)",
        kind: "openai",
        baseUrl: "https://generativelanguage.googleapis.com/v1beta/openai/",
        hint: "Gemini via Google's OpenAI-compatible endpoint.",
        docsUrl: "https://aistudio.google.com/app/apikey",
    },
    {
        id: "moonshot",
        label: "Moonshot (Kimi)",
        kind: "openai",
        baseUrl: "https://api.moonshot.ai/v1",
        hint: "Kimi models.",
        docsUrl: "https://platform.moonshot.ai/console/api-keys",
    },
    {
        id: "ollama",
        label: "Ollama (local)",
        kind: "ollama",
        baseUrl: "http://127.0.0.1:11434",
        hint: "Local Ollama server; models come from `ollama list`.",
        keyOptional: true,
    },
    {
        id: "lmstudio",
        label: "LM Studio (local)",
        kind: "openai",
        baseUrl: "http://127.0.0.1:1234/v1",
        hint: "Local LM Studio OpenAI-compatible server.",
        keyOptional: true,
    },
    {
        id: "custom",
        label: "Custom OpenAI-compatible",
        kind: "openai",
        baseUrl: "",
        hint: "Any endpoint implementing GET /models and POST /chat/completions.",
        keyOptional: true,
    },
];

export function presetById(id: string): ProviderPreset | undefined {
    return PROVIDER_PRESETS.find((preset) => preset.id === id);
}
