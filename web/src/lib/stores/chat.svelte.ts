import { ApiError, describeError, isAbortError } from "../api/http";
import { buildCompletionBody, postCompletion } from "../api/completionsApi";
import { flattenHistory, getChat } from "../api/chatsApi";
import { listModels } from "../api/modelsApi";
import { citationFromSource, toolNameFromItem } from "../api/realtimeDecode";
import type { RealtimeEvent } from "../api/realtimeDecode";
import type { AppMessage, CompletionMessage, ModelSummary } from "../api/types";
import { randomUuidV4 } from "../util/ids";
import { auth } from "./auth.svelte";
import { chatList } from "./chatList.svelte";
import { realtime } from "./realtime.svelte";

export type ConversationState = "ready" | "loading" | "error";

export type ChatThreadMessage = AppMessage & {
    reasoning?: string;
};

interface RunCompletionArgs {
    token: string;
    assistantId: string;
    chatId: string | null;
    model: string;
    history: CompletionMessage[];
    controller: AbortController;
}

/** Hard cap on a single completion so `streaming` can never hang. */
const STREAM_TIMEOUT_MS = 120_000;

class ChatStore {
    activeChatId = $state<string | null>(null);
    title = $state("");
    messages = $state<ChatThreadMessage[]>([]);
    state = $state<ConversationState>("ready");
    error = $state<string | null>(null);
    streaming = $state(false);
    models = $state<ModelSummary[]>([]);
    selectedModelId = $state("");
    permissionMode = $state("supervised");
    modelsLoading = $state(false);
    modelsError = $state<string | null>(null);

    private sendToken: string | null = null;
    private assistantId: string | null = null;
    private sendController: AbortController | null = null;
    private openGeneration = 0;
    private conversationEpoch = 0;
    private sendEpoch = 0;
    private activeKnownChatIds: Set<string> | null = null;
    private streamTimer: ReturnType<typeof setTimeout> | null = null;

    constructor() {
        realtime.subscribe((event) => this.handleRealtimeEvent(event));
    }

    async loadModels(): Promise<void> {
        this.modelsLoading = true;
        this.modelsError = null;
        try {
            const token = await auth.ensureFreshToken();
            const models = await listModels(token);
            this.models = models;
            if (!models.some((model) => model.id === this.selectedModelId)) {
                this.selectedModelId = models[0]?.id ?? "";
            }
        } catch (error) {
            if (error instanceof ApiError && error.status === 401)
                auth.markExpired();
            this.modelsError = describeError(error);
        } finally {
            this.modelsLoading = false;
        }
    }

    newChat(): void {
        this.cancelSend();
        this.conversationEpoch += 1;
        this.openGeneration += 1;
        if (this.activeChatId) void realtime.leaveChat(this.activeChatId);
        this.activeChatId = null;
        this.title = "";
        this.messages = [];
        this.state = "ready";
        this.error = null;
    }

    async openChat(chatId: string, title = ""): Promise<void> {
        this.cancelSend();
        const generation = ++this.openGeneration;
        this.conversationEpoch += 1;
        const previousChatId = this.activeChatId;
        this.activeChatId = chatId;
        this.title = title;
        this.messages = [];
        this.state = "loading";
        this.error = null;
        if (previousChatId && previousChatId !== chatId) {
            void realtime.leaveChat(previousChatId);
        }
        void realtime.joinChat(chatId).catch(() => undefined);
        try {
            const token = await auth.ensureFreshToken();
            const response = await getChat(token, chatId);
            if (
                generation !== this.openGeneration ||
                this.activeChatId !== chatId
            )
                return;
            this.messages = flattenHistory(response.chat?.history);
            this.title = response.title || response.chat?.title || title;
            this.state = "ready";
        } catch (error) {
            if (
                generation !== this.openGeneration ||
                this.activeChatId !== chatId
            )
                return;
            if (error instanceof ApiError && error.status === 401) {
                this.error =
                    "This conversation could not be opened. It may no longer exist.";
            } else {
                this.error = describeError(error);
            }
            this.state = "error";
        }
    }

    reset(): void {
        this.cancelSend();
        this.conversationEpoch += 1;
        this.openGeneration += 1;
        this.activeChatId = null;
        this.title = "";
        this.messages = [];
        this.state = "ready";
        this.error = null;
        this.models = [];
        this.selectedModelId = "";
        this.permissionMode = "supervised";
        this.modelsLoading = false;
        this.modelsError = null;
    }

    send(promptText: string): void {
        const prompt = promptText.trim();
        const model = this.selectedModelId;
        if (!prompt || this.streaming || this.state !== "ready" || !model)
            return;

        const chatId = this.activeChatId;
        const token = randomUuidV4();
        const assistantId = randomUuidV4();
        const nowSec = Math.floor(Date.now() / 1000); // message timestamps are Unix SECONDS

        const history: CompletionMessage[] = this.messages
            .filter(
                (message) =>
                    message.role === "user" ||
                    message.role === "assistant" ||
                    message.role === "system",
            )
            .map((message) => ({
                role: message.role as CompletionMessage["role"],
                content: message.content,
            }));
        history.push({ role: "user", content: prompt });

        const userMessage: AppMessage = {
            id: randomUuidV4(),
            role: "user",
            content: prompt,
            timestampSec: nowSec,
            done: true,
        };
        const assistantMessage: ChatThreadMessage = {
            id: assistantId,
            role: "assistant",
            content: "",
            timestampSec: nowSec,
            done: false,
            reasoning: "",
        };
        this.messages = [...this.messages, userMessage, assistantMessage];
        this.sendToken = token;
        this.assistantId = assistantId;
        this.streaming = true;
        this.error = null;
        const controller = new AbortController();
        this.sendController = controller;
        this.sendEpoch = this.conversationEpoch;
        this.activeKnownChatIds = new Set(
            chatList.chats.map((chat) => chat.id),
        );
        this.clearStreamTimer();
        this.streamTimer = setTimeout(
            () => this.onStreamTimeout(token),
            STREAM_TIMEOUT_MS,
        );
        void this.runCompletion({
            token,
            assistantId,
            chatId,
            model,
            history,
            controller,
        });
    }

    stop(): void {
        if (!this.streaming) return;
        this.cancelSend();
    }

    /** Re-fetch the active chat after a transport failure. */
    async retryOpen(): Promise<void> {
        if (this.activeChatId)
            await this.openChat(this.activeChatId, this.title);
        else this.newChat();
    }

    private cancelSend(): void {
        this.sendToken = null;
        this.sendController?.abort();
        this.sendController = null;
        this.activeKnownChatIds = null;
        this.clearStreamTimer();
        if (this.assistantId) this.markMessageDone(this.assistantId);
        this.assistantId = null;
        this.streaming = false;
    }

    private async runCompletion(args: RunCompletionArgs): Promise<void> {
        const { token, assistantId, chatId, model, history, controller } = args;
        let socketSid: string | null = null;
        try {
            await realtime.connect();
            socketSid = realtime.sessionId;
        } catch {
            socketSid = null;
        }
        if (this.sendToken !== token) return;
        if (chatId) void realtime.joinChat(chatId).catch(() => undefined);

        const body = buildCompletionBody({
            model,
            messages: history,
            assistantMessageId: assistantId,
            chatId,
            sessionId: socketSid,
            permissionMode: this.permissionMode,
        });
        const useSocket = socketSid !== null;
        try {
            const accessToken = await auth.ensureFreshToken();
            if (this.sendToken !== token) return;
            const response = await postCompletion(
                accessToken,
                body,
                controller.signal,
            );
            if (this.sendToken !== token) {
                void response.body?.cancel().catch(() => undefined);
                return;
            }
            // Always drain the SSE body: it now carries the server-assigned
            // chat_id/title so a brand-new chat is adopted deterministically
            // even when socket events are lost or delayed. Socket deltas stay
            // the content source when a socket is connected (`appendDeltas`).
            await this.consumeSse(response, assistantId, token, !useSocket);
        } catch (error) {
            if (isAbortError(error) || this.sendToken !== token) return;
            if (error instanceof ApiError && error.status === 401) {
                auth.markExpired();
                return;
            }
            this.failStream(token, assistantId, describeError(error));
        }
    }

    private async consumeSse(
        response: Response,
        assistantId: string,
        token: string,
        appendDeltas: boolean,
    ): Promise<void> {
        const body = response.body;
        let sseChatId: string | null = null;
        let sseTitle: string | null = null;
        if (!body) {
            if (this.sendToken === token)
                this.finishStream(this.activeChatId ?? "", null, token);
            return;
        }
        const reader = body.getReader();
        const decoder = new TextDecoder();
        let buffer = "";
        let terminal = false;
        try {
            while (!terminal) {
                const chunk = await reader.read();
                if (chunk.done) break;
                buffer += decoder.decode(chunk.value, { stream: true });
                let newline = buffer.indexOf("\n");
                while (newline >= 0) {
                    const line = buffer.slice(0, newline).replace(/\r$/, "");
                    buffer = buffer.slice(newline + 1);
                    newline = buffer.indexOf("\n");
                    if (!line.startsWith("data:")) continue;
                    const payload = line.slice(5).trim();
                    if (!payload) continue;
                    if (payload === "[DONE]") {
                        terminal = true;
                        break;
                    }
                    try {
                        const parsed = JSON.parse(payload) as Record<
                            string,
                            unknown
                        >;
                        if (
                            typeof parsed.chat_id === "string" &&
                            parsed.chat_id
                        ) {
                            sseChatId = parsed.chat_id;
                        }
                        if (typeof parsed.title === "string" && parsed.title) {
                            sseTitle = parsed.title;
                        }
                        const choices = parsed.choices as
                            Array<{ delta?: { content?: string } }> | undefined;
                        const delta = choices?.[0]?.delta?.content ?? "";
                        if (appendDeltas && delta && this.sendToken === token) {
                            this.appendToAssistant(assistantId, delta);
                        }
                    } catch {
                        // skip malformed frame
                    }
                }
                if (terminal) {
                    try {
                        await reader.cancel();
                    } catch {
                        // stream already closed
                    }
                }
            }
        } catch (error) {
            if (isAbortError(error) || this.sendToken !== token) return;
            throw error;
        } finally {
            reader.releaseLock();
        }
        if (this.sendToken !== token) return;
        this.finishStream(
            sseChatId ?? this.activeChatId ?? "",
            sseTitle,
            token,
        );
    }

    private handleRealtimeEvent(event: RealtimeEvent): void {
        switch (event.type) {
            case "delta": {
                if (!this.streaming || event.messageId !== this.assistantId)
                    return;
                this.appendToAssistant(event.messageId, event.text);
                break;
            }
            case "reasoningDelta": {
                if (!this.streaming || event.messageId !== this.assistantId)
                    return;
                this.appendReasoning(event.messageId, event.text);
                break;
            }
            case "toolItem": {
                if (!this.streaming || event.messageId !== this.assistantId)
                    return;
                if (event.completed) {
                    this.appendAuxMessage(
                        "tool",
                        `Tool: ${toolNameFromItem(event.item)}`,
                    );
                }
                break;
            }
            case "toolCall": {
                if (!this.streaming || event.messageId !== this.assistantId)
                    return;
                const status = event.call.status;
                const label = status
                    ? `${event.call.name} — ${status}`
                    : event.call.name;
                this.appendAuxMessage("tool", label);
                break;
            }
            case "source": {
                if (!this.streaming || event.messageId !== this.assistantId)
                    return;
                const citation = citationFromSource(event.source);
                if (citation)
                    this.appendAuxMessage(
                        "citation",
                        `Source: ${citation.title}`,
                    );
                break;
            }
            case "done": {
                if (!this.streaming || event.messageId !== this.assistantId)
                    return;
                if (this.sendToken) {
                    this.finishStream(
                        event.chatId,
                        event.title,
                        this.sendToken,
                    );
                }
                break;
            }
            case "error": {
                if (!this.streaming || event.messageId !== this.assistantId)
                    return;
                if (this.sendToken)
                    this.failStream(
                        this.sendToken,
                        this.assistantId,
                        event.message,
                    );
                break;
            }
            case "title": {
                if (
                    event.chatId === this.activeChatId ||
                    this.activeChatId === null
                ) {
                    this.title = event.title;
                }
                chatList.updateTitle(event.chatId, event.title);
                break;
            }
            default:
                break;
        }
    }

    private finishStream(
        chatId: string,
        title: string | null,
        token: string,
    ): void {
        if (this.sendToken !== token) return;
        const assistantId = this.assistantId;
        if (!assistantId) return;
        const content = this.messageContent(assistantId) ?? "";
        const reasoning = this.messageReasoning(assistantId) ?? "";
        this.markMessageDone(assistantId);
        this.streaming = false;
        this.sendToken = null;
        this.sendController = null;
        this.assistantId = null;
        this.clearStreamTimer();

        let adoptedChatId = chatId;
        let refreshList = true;
        if (adoptedChatId) {
            if (this.activeChatId === null) {
                this.activeChatId = adoptedChatId;
                void realtime.joinChat(adoptedChatId).catch(() => undefined);
            }
        } else if (this.activeChatId === null) {
            const knownChatIds = this.activeKnownChatIds ?? new Set<string>();
            this.activeKnownChatIds = null;
            refreshList = false; // adoptNewChat loads the list itself
            void this.adoptNewChat(knownChatIds, this.sendEpoch);
            adoptedChatId = "";
        }
        if (title) this.title = title;
        if (refreshList) void chatList.load();
        if (!content && !reasoning && adoptedChatId)
            void this.reconcileChat(adoptedChatId);
    }

    private failStream(
        token: string,
        assistantId: string | null,
        message: string,
    ): void {
        if (this.sendToken !== token || !assistantId) return;
        this.markMessageDone(assistantId);
        this.sendToken = null;
        this.assistantId = null;
        this.sendController?.abort();
        this.sendController = null;
        this.activeKnownChatIds = null;
        this.clearStreamTimer();
        this.streaming = false;
        this.error = message || "The response failed.";
    }

    private async adoptNewChat(
        knownChatIds: Set<string>,
        epoch: number,
    ): Promise<void> {
        // The new chat may not be committed yet when the terminal frame lands,
        // so retry the list diff briefly before giving up on adoption.
        for (let attempt = 0; attempt < 3; attempt += 1) {
            await chatList.load();
            if (
                this.conversationEpoch !== epoch ||
                this.activeChatId !== null ||
                this.streaming
            ) {
                return;
            }
            const created = chatList.chats.find(
                (chat) => !knownChatIds.has(chat.id),
            );
            if (created) {
                this.activeChatId = created.id;
                this.title = created.title;
                void realtime.joinChat(created.id).catch(() => undefined);
                return;
            }
            if (attempt < 2) {
                await new Promise((resolve) => setTimeout(resolve, 250));
            }
        }
    }

    private async reconcileChat(chatId: string): Promise<void> {
        try {
            const token = await auth.ensureFreshToken();
            const response = await getChat(token, chatId);
            if (this.activeChatId !== chatId || this.streaming) return;
            const flattened = flattenHistory(response.chat?.history);
            if (flattened.length > 0) this.messages = flattened;
        } catch {
            // keep streamed content
        }
    }

    private appendToAssistant(messageId: string, delta: string): void {
        if (!delta) return;
        this.messages = this.messages.map((message) =>
            message.id === messageId
                ? { ...message, content: message.content + delta }
                : message,
        );
    }

    private appendReasoning(messageId: string, delta: string): void {
        if (!delta) return;
        this.messages = this.messages.map((message) =>
            message.id === messageId
                ? {
                      ...message,
                      reasoning: (message.reasoning ?? "") + delta,
                  }
                : message,
        );
    }

    private appendAuxMessage(role: "tool" | "citation", content: string): void {
        this.messages = [
            ...this.messages,
            {
                id: randomUuidV4(),
                role,
                content,
                timestampSec: Math.floor(Date.now() / 1000),
                done: true,
            },
        ];
    }

    private markMessageDone(messageId: string): void {
        this.messages = this.messages.map((message) =>
            message.id === messageId ? { ...message, done: true } : message,
        );
    }

    private messageContent(messageId: string): string | null {
        return (
            this.messages.find((message) => message.id === messageId)
                ?.content ?? null
        );
    }

    private messageReasoning(messageId: string): string | null {
        return (
            this.messages.find((message) => message.id === messageId)
                ?.reasoning ?? null
        );
    }

    private clearStreamTimer(): void {
        if (this.streamTimer !== null) {
            clearTimeout(this.streamTimer);
            this.streamTimer = null;
        }
    }

    /** Watchdog: finalize a stalled send so `streaming` never sticks. */
    private onStreamTimeout(token: string): void {
        if (this.sendToken !== token) return;
        this.finishStream(this.activeChatId ?? "", null, token);
    }
}

export const chat = new ChatStore();
