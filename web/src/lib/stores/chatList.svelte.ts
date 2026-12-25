import { ApiError, describeError, isAbortError } from "../api/http";
import { listChats } from "../api/chatsApi";
import type { ChatSummary } from "../api/types";
import { auth } from "./auth.svelte";

export type ChatListState = "idle" | "loading" | "loaded" | "error";

class ChatListStore {
    state = $state<ChatListState>("idle");
    chats = $state<ChatSummary[]>([]);
    error = $state<string | null>(null);
    query = $state("");

    private generation = 0;
    private controller: AbortController | null = null;

    get visible(): ChatSummary[] {
        const query = this.query.trim().toLowerCase();
        if (!query) return this.chats;
        return this.chats.filter((chat) =>
            chat.title.toLowerCase().includes(query),
        );
    }

    async load(): Promise<void> {
        const generation = ++this.generation;
        this.controller?.abort();
        const controller = new AbortController();
        this.controller = controller;
        this.state = "loading";
        this.error = null;
        try {
            const token = await auth.ensureFreshToken();
            const chats = await listChats(token, controller.signal);
            if (generation !== this.generation) return;
            this.chats = chats;
            this.state = "loaded";
        } catch (error) {
            if (isAbortError(error) || generation !== this.generation) return;
            if (error instanceof ApiError && error.status === 401)
                auth.markExpired();
            this.error = describeError(error);
            this.state = "error";
        }
    }

    updateTitle(chatId: string, title: string): void {
        this.chats = this.chats.map((chat) =>
            chat.id === chatId ? { ...chat, title } : chat,
        );
    }

    reset(): void {
        this.generation += 1;
        this.controller?.abort();
        this.controller = null;
        this.state = "idle";
        this.chats = [];
        this.error = null;
        this.query = "";
    }
}

export const chatList = new ChatListStore();
