import { SocketIoClient } from "../api/socketio";
import type { RealtimeEvent } from "../api/realtimeDecode";
import { auth } from "./auth.svelte";

type EventListener = (event: RealtimeEvent) => void;

function socketUrl(): string {
    const protocol = window.location.protocol === "https:" ? "wss:" : "ws:";
    // Same-origin path (proxied in dev/preview, reverse-proxied in prod).
    return `${protocol}//${window.location.host}/ws/socket.io/?EIO=4&transport=websocket`;
}

/**
 * Realtime store: one socket.io connection authenticated with the session
 * access token. `sessionId` is the live socket sid — null when disconnected so
 * the completion body omits it (rule 3: never fabricated).
 */
class RealtimeStore {
    connected = $state(false);
    sid = $state<string | null>(null);

    private client: SocketIoClient | null = null;
    private readonly listeners = new Set<EventListener>();
    private joinedChatId: string | null = null;
    private unsubscribeToken: (() => void) | null = null;

    get sessionId(): string | null {
        return this.connected ? this.sid : null;
    }

    subscribe(listener: EventListener): () => void {
        this.listeners.add(listener);
        return () => {
            this.listeners.delete(listener);
        };
    }

    async connect(): Promise<void> {
        if (this.client?.isConnected) return;
        if (!auth.accessToken) throw new Error("Not signed in.");
        if (!this.client) {
            this.client = new SocketIoClient({
                url: socketUrl(),
                getToken: () => auth.accessToken,
                onEvent: (event) => {
                    for (const listener of this.listeners) listener(event);
                },
                onStateChange: (connected, sid) => {
                    this.connected = connected;
                    this.sid = sid;
                    if (connected && this.joinedChatId)
                        void this.emitJoin(this.joinedChatId);
                },
            });
            this.unsubscribeToken = auth.onTokenRotated((token) => {
                void this.client?.rotateToken(token);
            });
        }
        await this.client.connect();
    }

    disconnect(): void {
        this.unsubscribeToken?.();
        this.unsubscribeToken = null;
        const client = this.client;
        this.client = null;
        this.connected = false;
        this.sid = null;
        this.joinedChatId = null;
        client?.disconnect();
    }

    async joinChat(chatId: string): Promise<boolean> {
        this.joinedChatId = chatId;
        if (!this.client?.isConnected) {
            try {
                await this.connect();
            } catch {
                return false;
            }
        }
        if (this.joinedChatId !== chatId) return false;
        return this.emitJoin(chatId);
    }

    async leaveChat(chatId: string): Promise<void> {
        if (this.joinedChatId === chatId) this.joinedChatId = null;
        if (!this.client?.isConnected) return;
        try {
            await this.client.emitWithAck(
                "events:chat",
                { chat_id: chatId, data: { type: "leave" } },
                4000,
            );
        } catch {
            // best effort
        }
    }

    private async emitJoin(chatId: string): Promise<boolean> {
        const client = this.client;
        if (!client?.isConnected) return false;
        try {
            const ack = await client.emitWithAck(
                "events:chat",
                { chat_id: chatId, data: { type: "join" } },
                4000,
            );
            return ack === true;
        } catch {
            return false;
        }
    }
}

export const realtime = new RealtimeStore();
