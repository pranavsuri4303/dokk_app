/**
 * Minimal Engine.IO v4 / Socket.IO v5 websocket-only client (no dependency).
 * CONNECT auth is `{"token": <session access token>}` — never an sk- API key (rule 2).
 */

import { decodeEnvelope } from "./realtimeDecode";
import type { RealtimeEvent } from "./realtimeDecode";

export interface SocketIoClientOptions {
    url: string;
    getToken: () => string | null;
    onEvent: (event: RealtimeEvent) => void;
    onStateChange?: (connected: boolean, sid: string | null) => void;
}

interface ConnectWaiter {
    resolve: () => void;
    reject: (error: Error) => void;
}

interface PendingAck {
    resolve: (value: unknown) => void;
    reject: (error: Error) => void;
    timer: ReturnType<typeof setTimeout>;
}

function splitLeadingDigits(input: string): { digits: string; rest: string } {
    let index = 0;
    while (index < input.length) {
        const code = input.charCodeAt(index);
        if (code < 48 || code > 57) break;
        index += 1;
    }
    return { digits: input.slice(0, index), rest: input.slice(index) };
}

function parseJson(input: string): unknown {
    try {
        return JSON.parse(input) as unknown;
    } catch {
        return undefined;
    }
}

export class SocketIoClient {
    private readonly options: SocketIoClientOptions;
    private ws: WebSocket | null = null;
    private sid: string | null = null;
    private connected = false;
    private stopped = false;
    private everConnected = false;
    private reconnectAttempts = 0;
    private reconnectTimer: ReturnType<typeof setTimeout> | null = null;
    private connectWaiters: ConnectWaiter[] = [];
    private readonly pendingAcks = new Map<number, PendingAck>();
    private nextAckId = 1;

    constructor(options: SocketIoClientOptions) {
        this.options = options;
    }

    get isConnected(): boolean {
        return this.connected;
    }

    get sessionId(): string | null {
        return this.connected ? this.sid : null;
    }

    connect(): Promise<void> {
        if (this.connected) return Promise.resolve();
        this.stopped = false;
        return new Promise((resolve, reject) => {
            this.connectWaiters.push({ resolve, reject });
            if (this.ws) return;
            this.clearReconnect();
            this.openSocket();
        });
    }

    disconnect(): void {
        this.stopped = true;
        this.clearReconnect();
        const error = new Error("Realtime connection closed.");
        this.rejectPending(error);
        const waiters = this.connectWaiters;
        this.connectWaiters = [];
        for (const waiter of waiters) waiter.reject(error);
        const ws = this.ws;
        const wasConnected = this.connected;
        this.ws = null;
        this.connected = false;
        this.sid = null;
        this.everConnected = false;
        this.closeSocket(ws);
        if (wasConnected) this.options.onStateChange?.(false, null);
    }

    emit(event: string, payload?: unknown): void {
        if (!this.connected) return;
        const args = payload === undefined ? [event] : [event, payload];
        this.sendRaw(`42${JSON.stringify(args)}`);
    }

    emitWithAck(
        event: string,
        payload?: unknown,
        timeoutMs = 5000,
    ): Promise<unknown> {
        if (!this.connected)
            return Promise.reject(
                new Error("Realtime connection is not open."),
            );
        const id = this.nextAckId;
        this.nextAckId += 1;
        const args = payload === undefined ? [event] : [event, payload];
        return new Promise((resolve, reject) => {
            const timer = setTimeout(() => {
                this.pendingAcks.delete(id);
                reject(new Error("Realtime acknowledgement timed out."));
            }, timeoutMs);
            this.pendingAcks.set(id, { resolve, reject, timer });
            if (!this.sendRaw(`42${id}${JSON.stringify(args)}`)) {
                clearTimeout(timer);
                this.pendingAcks.delete(id);
                reject(new Error("Realtime connection is not open."));
            }
        });
    }

    async rotateToken(token: string): Promise<void> {
        if (!this.connected) return;
        try {
            await this.emitWithAck("user-join", { auth: { token } }, 3000);
        } catch {
            // best effort — a reconnect re-evaluates getToken() with the fresh token
        }
    }

    private openSocket(): void {
        if (this.stopped) return;
        let socket: WebSocket;
        try {
            socket = new WebSocket(this.options.url);
        } catch {
            this.teardown(new Error("Could not open the realtime connection."));
            return;
        }
        this.ws = socket;
        socket.onmessage = (event: MessageEvent) => {
            if (typeof event.data === "string") this.handleMessage(event.data);
        };
        socket.onclose = () => {
            if (this.ws === socket) this.handleClose();
        };
        socket.onerror = () => {
            // browsers fire onclose after onerror
        };
    }

    private handleMessage(raw: string): void {
        const engineType = raw.charAt(0);
        const payload = raw.slice(1);
        switch (engineType) {
            case "0": // Engine.IO OPEN → send Socket.IO CONNECT with auth
                this.sendSocketConnect();
                break;
            case "1": // Engine.IO CLOSE
                this.handleClose();
                break;
            case "2": // Engine.IO PING → PONG
                this.sendRaw("3");
                break;
            case "4": // Engine.IO MESSAGE → Socket.IO packet
                this.handleSocketPacket(payload);
                break;
            default:
                break;
        }
    }

    private sendSocketConnect(): void {
        const token = this.options.getToken();
        if (!token) {
            this.teardown(new Error("Not signed in."));
            return;
        }
        this.sendRaw(`40${JSON.stringify({ token })}`);
    }

    private handleSocketPacket(payload: string): void {
        const type = payload.charAt(0);
        const body = payload.slice(1);
        switch (type) {
            case "0": {
                const data = parseJson(body) as { sid?: unknown } | undefined;
                const sid =
                    data && typeof data.sid === "string" ? data.sid : null;
                if (sid) this.onConnected(sid);
                break;
            }
            case "1":
                this.handleClose();
                break;
            case "2":
                this.handleSocketEvent(body);
                break;
            case "3":
                this.handleSocketAck(body);
                break;
            case "4": {
                const data = parseJson(body) as
                    { message?: unknown } | undefined;
                const message =
                    data && typeof data.message === "string"
                        ? data.message
                        : "Realtime authentication failed.";
                this.teardown(new Error(message));
                break;
            }
            default:
                break;
        }
    }

    private handleSocketEvent(body: string): void {
        const { rest } = splitLeadingDigits(body);
        const parsed = parseJson(rest);
        if (!Array.isArray(parsed) || parsed[0] !== "events") return;
        for (let index = 1; index < parsed.length; index += 1) {
            for (const event of decodeEnvelope(parsed[index]))
                this.options.onEvent(event);
        }
    }

    private handleSocketAck(body: string): void {
        const { digits, rest } = splitLeadingDigits(body);
        if (!digits) return;
        const id = Number(digits);
        const pending = this.pendingAcks.get(id);
        if (!pending) return;
        this.pendingAcks.delete(id);
        clearTimeout(pending.timer);
        const parsed = parseJson(rest);
        pending.resolve(Array.isArray(parsed) ? parsed[0] : parsed);
    }

    private onConnected(sid: string): void {
        this.sid = sid;
        this.connected = true;
        this.everConnected = true;
        this.reconnectAttempts = 0;
        this.clearReconnect();
        const waiters = this.connectWaiters;
        this.connectWaiters = [];
        for (const waiter of waiters) waiter.resolve();
        this.options.onStateChange?.(true, sid);
    }

    private handleClose(): void {
        this.teardown(new Error("Realtime connection closed."));
    }

    private teardown(error: Error): void {
        const wasConnected = this.connected;
        const ws = this.ws;
        this.ws = null;
        this.connected = false;
        this.sid = null;
        this.closeSocket(ws);
        this.rejectPending(error);
        const waiters = this.connectWaiters;
        this.connectWaiters = [];
        for (const waiter of waiters) waiter.reject(error);
        if (wasConnected) this.options.onStateChange?.(false, null);
        if (!this.stopped && this.everConnected) this.scheduleReconnect();
    }

    private closeSocket(ws: WebSocket | null): void {
        if (!ws) return;
        ws.onopen = null;
        ws.onmessage = null;
        ws.onerror = null;
        ws.onclose = null;
        try {
            ws.close();
        } catch {
            // already closed
        }
    }

    private rejectPending(error: Error): void {
        for (const [id, pending] of this.pendingAcks) {
            clearTimeout(pending.timer);
            pending.reject(error);
            this.pendingAcks.delete(id);
        }
    }

    private clearReconnect(): void {
        if (this.reconnectTimer !== null) {
            clearTimeout(this.reconnectTimer);
            this.reconnectTimer = null;
        }
    }

    private scheduleReconnect(): void {
        if (this.stopped || this.reconnectTimer !== null) return;
        const delay = Math.min(1000 * 2 ** this.reconnectAttempts, 5000);
        this.reconnectAttempts += 1;
        this.reconnectTimer = setTimeout(() => {
            this.reconnectTimer = null;
            if (!this.stopped) this.openSocket();
        }, delay);
    }

    private sendRaw(data: string): boolean {
        const ws = this.ws;
        if (!ws || ws.readyState !== WebSocket.OPEN) return false;
        try {
            ws.send(data);
            return true;
        } catch {
            return false;
        }
    }
}
