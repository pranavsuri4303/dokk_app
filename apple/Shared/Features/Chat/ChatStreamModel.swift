import DokkCore
import Foundation
import Observation

// MARK: - Stream item types

/// A single rendered item in the conversation stream, tagged by role so the
/// view can apply the correct bubble styling. Tool events, citations, and
/// status updates are interleaved with user and assistant messages.
public enum StreamItemRole: Equatable, Sendable {
    case user
    case assistant
    case tool
    case citation
    case status
    case error
}

public enum StreamItem: Identifiable, Equatable, Sendable {
    /// A user or assistant message whose content may grow during streaming.
    case message(id: String, role: StreamItemRole, content: String, isComplete: Bool)
    /// A tool/sub-agent event rendered as a collapsible row.
    case tool(id: String, parentMessageId: String, name: String, detail: String, completed: Bool)
    /// A RAG/knowledge citation.
    case citation(id: String, parentMessageId: String, title: String, url: String)
    /// Server status update.
    case status(id: String, parentMessageId: String, text: String)
    /// Stream error.
    case streamError(id: String, parentMessageId: String, message: String)

    public var id: String {
        switch self {
        case .message(let id, _, _, _): return id
        case .tool(let id, _, _, _, _): return id
        case .citation(let id, _, _, _): return id
        case .status(let id, _, _): return id
        case .streamError(let id, _, _): return id
        }
    }
}

// MARK: - Model

/// View model for a single conversation with native streaming event rendering.
/// Takes a `DokkController` directly so it can live in `DokkShared` without
/// depending on `DokkBridge`. The app target or bridge wires the controller.
///
/// Manages: chat history fetch, new-chat creation, message send, streaming
/// subscription, cancellation, and stale-load guards.
@MainActor
@Observable
public final class ChatStreamModel {
    public enum ModelState: Equatable {
        case idle
        case loading
        case ready
        case streaming
        case error(String)
    }

    // Public surface

    public private(set) var state: ModelState = .idle
    public private(set) var items: [StreamItem] = []
    public var draft: String = ""
    public private(set) var title: String = ""
    public private(set) var activeChatId: String?

    // Internal

    private let controller: DokkController?
    private let streamSource: any StreamSource
    private var loadGeneration = 0
    private var streamTask: Task<Void, Never>?
    private var streamToken: UUID?

    /// The assistant message id being built from deltas during streaming.
    private var currentAssistantId: String?

    /// Seam so the model can be tested with a scripted event source.
    /// All types are qualified as `DokkCore.*` to avoid ambiguity with the
    /// hand-written `DokkShared.DokkStreamEvent` mirror.
    public protocol StreamSource: AnyObject, Sendable {
        func streamEvents(chatId: String) -> AsyncStream<DokkCore.DokkStreamEvent>
        func fetchMessages(chatId: String) async -> [DokkMessage]
    }

    /// Convenience init: uses the real controller for both REST and streaming.
    public init(controller: DokkController) {
        self.controller = controller
        self.streamSource = ControllerStreamSource(controller: controller)
    }

    /// Testing init with a scripted source.
    public init(streamSource: any StreamSource) {
        self.controller = nil
        self.streamSource = streamSource
    }

    // MARK: - Chat lifecycle

    /// Load history for an existing chat. Cancels any in-progress stream.
    public func open(chatId: String, title: String) async {
        cancelStream()
        loadGeneration &+= 1
        let generation = loadGeneration
        activeChatId = chatId
        self.title = title
        items = []
        state = .loading
        currentAssistantId = nil

        let messages = await streamSource.fetchMessages(chatId: chatId)

        guard !Task.isCancelled, loadGeneration == generation, activeChatId == chatId
        else { return }

        for msg in messages {
            let role: StreamItemRole = msg.role == "user" ? .user : .assistant
            let item = StreamItem.message(
                id: msg.id, role: role, content: msg.content, isComplete: true)
            items.append(item)
        }
        state = .ready
    }

    /// Start a new conversation: send the first message via the vendor-native
    /// new-chat path and adopt the server-assigned `chat_id` from stream events.
    public func startNewChat(modelId: String) {
        guard !draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
            state != .loading, state != .streaming
        else { return }

        let prompt = draft.trimmingCharacters(in: .whitespacesAndNewlines)
        draft = ""
        items = []
        currentAssistantId = nil
        activeChatId = nil  // server assigns it
        title = ""

        // Append the user message locally.
        let userMsgId = UUID().uuidString
        items.append(.message(id: userMsgId, role: .user, content: prompt, isComplete: true))

        // Append a placeholder for the assistant reply.
        let assistantId = UUID().uuidString
        currentAssistantId = assistantId
        items.append(.message(id: assistantId, role: .assistant, content: "", isComplete: false))

        // Kick off the new-chat completion and streaming.
        let token = UUID()
        streamToken = token
        state = .streaming
        let task = Task { [weak self] in
            guard let self else { return }
            await self.runNewChatStream(
                modelId: modelId, content: prompt, assistantId: assistantId, token: token)
        }
        streamTask = task
    }

    /// Send a message in an existing chat (has `chat_id`).
    public func send(modelId: String) {
        guard let chatId = activeChatId,
            !draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
            state != .loading, state != .streaming
        else { return }

        let prompt = draft.trimmingCharacters(in: .whitespacesAndNewlines)
        draft = ""

        let userMsgId = UUID().uuidString
        items.append(.message(id: userMsgId, role: .user, content: prompt, isComplete: true))

        let assistantId = UUID().uuidString
        currentAssistantId = assistantId
        items.append(.message(id: assistantId, role: .assistant, content: "", isComplete: false))

        let token = UUID()
        streamToken = token
        state = .streaming
        let task = Task { [weak self] in
            guard let self else { return }
            await self.runStream(
                chatId: chatId, modelId: modelId, content: prompt,
                assistantId: assistantId, token: token)
        }
        streamTask = task
    }

    /// Cancel the active stream. Idempotent, safe to call on disappear or
    /// chat switch.
    public func cancelStream() {
        streamTask?.cancel()
        streamTask = nil
        streamToken = nil
        if state == .streaming { state = .ready }
        // Mark the current assistant message as complete.
        if let id = currentAssistantId, let index = items.firstIndex(where: { $0.id == id }) {
            if case .message(_, let role, let content, _) = items[index] {
                items[index] = .message(id: id, role: role, content: content, isComplete: true)
            }
        }
        currentAssistantId = nil
    }

    // MARK: - Streaming engine

    private func runStream(
        chatId: String, modelId: String, content: String,
        assistantId: String, token: UUID
    ) async {
        defer { cleanup(token: token) }

        // Fire the completion (REST) when a real controller is available.
        // When testing with a scripted StreamSource, skip the REST call and
        // stream directly from pre-built events.
        if let c = controller {
            do {
                _ = try await c.sendMessage(
                    chatId: chatId, modelId: modelId, content: content)
            } catch {
                handleError(
                    assistantId: assistantId, token: token,
                    message: error.localizedDescription)
                return
            }
        }

        // Subscribe to the event stream.
        let eventStream = streamSource.streamEvents(chatId: chatId)
        guard !Task.isCancelled, streamToken == token, activeChatId == chatId else { return }

        for await event in eventStream {
            guard !Task.isCancelled, streamToken == token else { break }
            guard activeChatId == nil || activeChatId == chatId else { break }
            apply(event: event, assistantId: assistantId, chatId: chatId, token: token)
        }
    }

    private func runNewChatStream(
        modelId: String, content: String, assistantId: String, token: UUID
    ) async {
        defer { cleanup(token: token) }

        // Vendor-native new-chat path: sendNewMessage kicks off the server
        // agent loop. When testing with a scripted StreamSource, skip the
        // REST call and stream directly from pre-built events.
        if let c = controller {
            do {
                _ = try await c.sendNewMessage(modelId: modelId, content: content)
            } catch {
                handleError(
                    assistantId: assistantId, token: token,
                    message: error.localizedDescription)
                return
            }
        }

        // For new chats, activeChatId is nil — use a placeholder for the
        // subscription. The server-assigned chatId arrives in the first
        // event and is adopted in applyDone/applyDelta. The scripted test
        // source ignores the argument.
        let subChatId = activeChatId ?? "new-chat-placeholder"
        let eventStream = streamSource.streamEvents(chatId: subChatId)
        guard !Task.isCancelled, streamToken == token else { return }

        for await event in eventStream {
            guard !Task.isCancelled, streamToken == token else { break }
            guard activeChatId == nil || activeChatId == subChatId else { break }
            apply(event: event, assistantId: assistantId, chatId: subChatId, token: token)
        }
    }

    // MARK: - Event application

    // All event types qualified as DokkCore.DokkStreamEvent to avoid
    // ambiguity with the hand-written DokkShared.DokkStreamEvent mirror.
    private func apply(
        event: DokkCore.DokkStreamEvent, assistantId: String,
        chatId _: String, token: UUID
    ) {
        guard streamToken == token else { return }

        switch event {
        case .delta(_, let msgId, let text, _):
            applyDelta(assistantId: assistantId, messageId: msgId, text: text)
        case .reasoningDelta(_, let msgId, let text, _):
            applyReasoningDelta(assistantId: assistantId, messageId: msgId, text: text)
        case .toolItem(_, let toolMsgId, let itemJson, let completed):
            applyToolItem(itemId: toolMsgId, json: itemJson, completed: completed)
        case .source(_, let srcMsgId, let sourceJson):
            applyCitation(itemId: srcMsgId, json: sourceJson)
        case .status(_, let statusMsgId, let statusJson):
            applyStatus(itemId: statusMsgId, json: statusJson)
        case .done(let doneChatId, _, let newTitle, _, _):
            applyDone(assistantId: assistantId, chatId: doneChatId, title: newTitle)
        case .error(_, let errMsgId, let message):
            applyError(assistantId: assistantId, messageId: errMsgId, message: message)
        case .title(let titleChatId, let newTitle):
            if titleChatId == activeChatId { title = newTitle }
        case .snapshot, .toolArgsDelta, .resync, .unrecognized:
            break  // not rendered yet
        }
    }

    private func applyDelta(assistantId: String, messageId _: String, text: String) {
        guard let index = items.firstIndex(where: { $0.id == assistantId }) else { return }
        if case .message(let id, let role, let existing, _) = items[index] {
            items[index] = .message(id: id, role: role, content: existing + text, isComplete: false)
        }
    }

    private func applyReasoningDelta(assistantId: String, messageId _: String, text: String) {
        guard let index = items.firstIndex(where: { $0.id == assistantId }) else { return }
        if case .message(let id, let role, let existing, _) = items[index] {
            let prefix = existing.isEmpty ? "[thinking]\n" : ""
            items[index] = .message(
                id: id, role: role,
                content: existing + prefix + text, isComplete: false)
        }
    }

    private func applyToolItem(itemId: String, json: String, completed: Bool) {
        let name = parseToolName(json: json)
        let aid = currentAssistantId ?? ""
        items.append(
            .tool(
                id: "tool-\(itemId)-\(UUID().uuidString.prefix(6))",
                parentMessageId: aid,
                name: name,
                detail: json,
                completed: completed))
    }

    private func applyCitation(itemId: String, json: String) {
        guard let citation = parseCitation(json: json) else { return }
        let aid = currentAssistantId ?? ""
        items.append(
            .citation(
                id: "cite-\(itemId)-\(UUID().uuidString.prefix(6))",
                parentMessageId: aid,
                title: citation.title,
                url: citation.url))
    }

    private func applyStatus(itemId: String, json: String) {
        let text = parseStatusText(json: json)
        let aid = currentAssistantId ?? ""
        items.append(
            .status(
                id: "status-\(itemId)",
                parentMessageId: aid,
                text: text))
    }

    private func applyDone(assistantId: String, chatId: String?, title: String?) {
        // Adopt the server-assigned chat_id for new-chat flows.
        if let cid = chatId, activeChatId == nil {
            activeChatId = cid
        }
        if let t = title, self.title.isEmpty {
            self.title = t
        }
        // Mark the assistant message as complete.
        if let index = items.firstIndex(where: { $0.id == assistantId }) {
            if case .message(let id, let role, let content, _) = items[index] {
                items[index] = .message(id: id, role: role, content: content, isComplete: true)
            }
        }
        currentAssistantId = nil
        state = .ready
    }

    private func applyError(assistantId: String, messageId: String, message: String) {
        let aid = currentAssistantId ?? ""
        items.append(
            .streamError(
                id: "err-\(messageId)",
                parentMessageId: aid,
                message: message))
        if let index = items.firstIndex(where: { $0.id == assistantId }) {
            if case .message(let id, let role, let content, _) = items[index] {
                items[index] = .message(id: id, role: role, content: content, isComplete: true)
            }
        }
        currentAssistantId = nil
        state = .error(message)
    }

    private func handleError(assistantId: String, token: UUID, message: String) {
        guard streamToken == token else { return }
        applyError(assistantId: assistantId, messageId: assistantId, message: message)
    }

    private func cleanup(token: UUID) {
        guard streamToken == token else { return }
        streamTask = nil
        streamToken = nil
        if state == .streaming { state = .ready }
    }
}

// MARK: - Real controller stream source

/// Adapts the real `DokkController` + streaming bridge into the model's
/// `StreamSource` seam. Created during wiring in the app or bridge layer.
final class ControllerStreamSource: ChatStreamModel.StreamSource, @unchecked Sendable {
    private let controller: DokkController
    private let lock = NSLock()
    private var activeSubscription: DokkSubscription?
    private var activeListeners: [ObjectIdentifier: InternalStreamListener] = [:]

    init(controller: DokkController) {
        self.controller = controller
    }

    func fetchMessages(chatId: String) async -> [DokkMessage] {
        (try? await controller.chatMessages(chatId: chatId)) ?? []
    }

    func streamEvents(chatId: String) -> AsyncStream<DokkCore.DokkStreamEvent> {
        let (stream, continuation) = AsyncStream<DokkCore.DokkStreamEvent>.makeStream()
        let listenerId = ObjectIdentifier(continuation as AnyObject)
        let listener = InternalStreamListener(continuation: continuation) { [weak self] in
            self?.removeListener(id: listenerId)
        }

        // Lock usage is scoped and non-recursive: safe in sendable context.
        lock.lock()
        activeListeners[listenerId] = listener
        lock.unlock()

        let task = Task { [weak self] in
            guard let self else { return }
            do {
                let subscription = try await self.controller.subscribe(
                    chatId: chatId, listener: listener)
                self.lock.lock()
                self.activeSubscription = subscription
                self.lock.unlock()
            } catch {
                continuation.finish()
            }
        }

        continuation.onTermination = { [weak self] _ in
            task.cancel()
            self?.cancelSubscription()
        }

        return stream
    }

    private func removeListener(id: ObjectIdentifier) {
        lock.lock()
        activeListeners.removeValue(forKey: id)
        lock.unlock()
    }

    private func cancelSubscription() {
        lock.lock()
        let sub = activeSubscription
        activeSubscription = nil
        lock.unlock()
        sub?.cancel()
    }
}

/// Listener owned by ControllerStreamSource; yields events into the
/// continuation. Conforms to `DokkCore.DokkEventListener` (from generated
/// bindings), not the shadow type.
private final class InternalStreamListener: DokkCore.DokkEventListener, @unchecked Sendable {
    private let continuation: AsyncStream<DokkCore.DokkStreamEvent>.Continuation
    private let onDeinit: () -> Void

    init(
        continuation: AsyncStream<DokkCore.DokkStreamEvent>.Continuation,
        onDeinit: @escaping () -> Void
    ) {
        self.continuation = continuation
        self.onDeinit = onDeinit
    }

    deinit { onDeinit() }

    func onEvent(event: DokkCore.DokkStreamEvent) {
        continuation.yield(event)
        if case .done = event {
            continuation.finish()
        }
    }
}

// MARK: - JSON parsing helpers

private func parseToolName(json: String) -> String {
    guard let data = json.data(using: .utf8),
        let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any]
    else { return "tool" }
    if let name = obj["name"] as? String { return name }
    if let type = obj["type"] as? String {
        if type == "function_call",
            let fc = obj["function"] as? [String: Any],
            let fcName = fc["name"] as? String
        {
            return fcName
        }
        if type == "web_search_call" { return "web search" }
        return type
    }
    return "tool"
}

/// Parse a citation from the vendor wire shape:
/// `{source: {name, url?}, document: [...], metadata: [{source, name}]}`.
/// Title always comes from `source.name`. URL is `source.url` with a
/// fallback to `metadata[0].source` for `view_file` / `fetch_url` variants
/// that carry the locator in metadata instead of inside `source`.
private func parseCitation(json: String) -> (title: String, url: String)? {
    guard let data = json.data(using: .utf8),
        let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
        let source = obj["source"] as? [String: Any]
    else { return nil }
    let title = source["name"] as? String ?? "source"
    let url =
        source["url"] as? String
        ?? (obj["metadata"] as? [[String: Any]])?.first?["source"] as? String
        ?? ""
    return (title: title, url: url)
}

private func parseStatusText(json: String) -> String {
    guard let data = json.data(using: .utf8),
        let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any]
    else { return json }
    if let description = obj["description"] as? String { return description }
    if let action = obj["action"] as? String { return action }
    if let status = obj["status"] as? String { return status }
    return json
}
