import DokkCore
import DokkDesignSystem
import Foundation
import Observation

/// View model for a single conversation with native streaming event rendering.
/// Accepts injected `DokkController` and `StreamSource` so the Shared module
/// owns no infrastructure construction (DIP). The Bridge module wires the
/// real adapter via the convenience init extension.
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

    public internal(set) var state: ModelState = .idle
    public private(set) var items: [StreamItem] = []
    public private(set) var reasoningByAssistantId: [String: String] = [:]
    public var draft: String = ""
    public private(set) var title: String = ""
    public private(set) var activeChatId: String?
    public var activeModelId: String = "qwen3.8-max"

    let controller: DokkController?
    let streamSource: any StreamSource
    var loadGeneration = 0
    var streamTask: Task<Void, Never>?
    var streamToken: UUID?
    var currentAssistantId: String?

    /// Seam so the model can be tested with a scripted event source.
    public protocol StreamSource: AnyObject, Sendable {
        func streamEvents(chatId: String) -> AsyncStream<DokkCore.DokkStreamEvent>
        func fetchMessages(chatId: String) async -> [DokkMessage]
    }

    /// Testing init with a scripted source. Delegates to the injected
    /// init with a nil controller.
    public convenience init(streamSource: any StreamSource) {
        self.init(controller: nil, streamSource: streamSource)
    }

    /// Injected init: controller for REST calls, streamSource for realtime.
    public init(controller: DokkController?, streamSource: any StreamSource) {
        self.controller = controller
        self.streamSource = streamSource
    }

    // MARK: - Chat lifecycle

    public func open(chatId: String, title: String) async {
        cancelStream()
        loadGeneration &+= 1
        let generation = loadGeneration
        activeChatId = chatId
        self.title = title
        items = []
        reasoningByAssistantId = [:]
        state = .loading
        currentAssistantId = nil

        let messages = await streamSource.fetchMessages(chatId: chatId)

        guard !Task.isCancelled, loadGeneration == generation,
            activeChatId == chatId
        else { return }

        for msg in messages {
            let role: StreamItemRole = msg.role == "user" ? .user : .assistant
            items.append(
                .message(
                    id: msg.id, role: role, content: msg.content,
                    isComplete: true))
        }
        state = .ready
    }

    public func startNewChat(modelId: String) {
        guard !draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
            state != .loading, state != .streaming
        else { return }

        let prompt = draft.trimmingCharacters(in: .whitespacesAndNewlines)
        draft = ""
        items = []
        reasoningByAssistantId = [:]
        currentAssistantId = nil
        activeChatId = nil
        title = ""

        let userMsgId = UUID().uuidString
        items.append(
            .message(
                id: userMsgId, role: .user, content: prompt, isComplete: true))

        let assistantId = UUID().uuidString
        currentAssistantId = assistantId
        items.append(
            .message(
                id: assistantId, role: .assistant, content: "",
                isComplete: false))

        let token = UUID()
        streamToken = token
        state = .streaming
        let task = Task { [weak self] in
            guard let self else { return }
            await self.runNewChatStream(
                modelId: modelId, content: prompt, assistantId: assistantId,
                token: token)
        }
        streamTask = task
    }

    public func send(modelId: String) {
        guard let chatId = activeChatId,
            !draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
            state != .loading, state != .streaming
        else { return }

        let prompt = draft.trimmingCharacters(in: .whitespacesAndNewlines)
        draft = ""

        let userMsgId = UUID().uuidString
        items.append(
            .message(
                id: userMsgId, role: .user, content: prompt, isComplete: true))

        let assistantId = UUID().uuidString
        currentAssistantId = assistantId
        items.append(
            .message(
                id: assistantId, role: .assistant, content: "",
                isComplete: false))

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

    public func cancelStream() {
        streamTask?.cancel()
        streamTask = nil
        streamToken = nil
        if state == .streaming { state = .ready }
        if let id = currentAssistantId,
            let index = items.firstIndex(where: { $0.id == id })
        {
            if case .message(_, let role, let content, _) = items[index] {
                items[index] = .message(
                    id: id, role: role, content: content, isComplete: true)
            }
        }
        currentAssistantId = nil
    }

    // MARK: - Event application

    func apply(
        event: DokkCore.DokkStreamEvent, assistantId: String,
        chatId _: String, token: UUID
    ) {
        guard streamToken == token else { return }

        switch event {
        case .delta(_, let msgId, let text, _):
            applyDelta(assistantId: assistantId, messageId: msgId, text: text)
        case .reasoningDelta(_, let msgId, let text, _):
            applyReasoningDelta(
                assistantId: assistantId, messageId: msgId, text: text)
        case .toolItem(_, let toolMsgId, let itemJson, let completed):
            applyToolItem(
                itemId: toolMsgId, json: itemJson, completed: completed)
        case .source(_, let srcMsgId, let sourceJson):
            applyCitation(itemId: srcMsgId, json: sourceJson)
        case .status(_, let statusMsgId, let statusJson):
            applyStatus(itemId: statusMsgId, json: statusJson)
        case .done(let doneChatId, _, let newTitle, _, _):
            applyDone(
                assistantId: assistantId, chatId: doneChatId, title: newTitle)
        case .error(_, let errMsgId, let message):
            applyError(
                assistantId: assistantId, messageId: errMsgId, message: message)
        case .title(let titleChatId, let newTitle):
            if titleChatId == activeChatId { title = newTitle }
        case .snapshot, .toolArgsDelta, .resync, .unrecognized:
            break
        }
    }

    private func applyDelta(
        assistantId: String, messageId _: String, text: String
    ) {
        guard let index = items.firstIndex(where: { $0.id == assistantId })
        else { return }
        if case .message(let id, let role, let existing, _) = items[index] {
            items[index] = .message(
                id: id, role: role, content: existing + text, isComplete: false)
        }
    }

    private func applyReasoningDelta(
        assistantId: String, messageId _: String, text: String
    ) {
        reasoningByAssistantId[assistantId, default: ""] += text
        guard let index = items.firstIndex(where: { $0.id == assistantId })
        else { return }
        if case .message(let id, let role, let existing, _) = items[index] {
            items[index] = .message(
                id: id, role: role, content: existing, isComplete: false)
        }
    }

    public func reasoning(for assistantId: String) -> String {
        reasoningByAssistantId[assistantId] ?? ""
    }

    private func applyToolItem(
        itemId: String, json: String, completed: Bool
    ) {
        let name = DokkEventParsers.parseToolName(json: json)
        let aid = currentAssistantId ?? ""
        items.append(
            .tool(
                id: "tool-\(itemId)-\(UUID().uuidString.prefix(6))",
                parentMessageId: aid, name: name, detail: json,
                completed: completed))
    }

    private func applyCitation(itemId: String, json: String) {
        guard let citation = DokkEventParsers.parseCitation(json: json)
        else { return }
        let aid = currentAssistantId ?? ""
        items.append(
            .citation(
                id: "cite-\(itemId)-\(UUID().uuidString.prefix(6))",
                parentMessageId: aid, title: citation.title,
                url: citation.url))
    }

    private func applyStatus(itemId: String, json: String) {
        let text = DokkEventParsers.parseStatusText(json: json)
        let aid = currentAssistantId ?? ""
        items.append(
            .status(
                id: "status-\(itemId)", parentMessageId: aid, text: text))
    }

    private func applyDone(
        assistantId: String, chatId: String?, title: String?
    ) {
        if let cid = chatId, activeChatId == nil { activeChatId = cid }
        if let t = title, self.title.isEmpty { self.title = t }
        if let index = items.firstIndex(where: { $0.id == assistantId }) {
            if case .message(let id, let role, let content, _) = items[index] {
                items[index] = .message(
                    id: id, role: role, content: content, isComplete: true)
            }
        }
        currentAssistantId = nil
        state = .ready
    }

    func applyError(
        assistantId: String, messageId: String, message: String
    ) {
        let aid = currentAssistantId ?? ""
        items.append(
            .streamError(
                id: "err-\(messageId)", parentMessageId: aid, message: message))
        if let index = items.firstIndex(where: { $0.id == assistantId }) {
            if case .message(let id, let role, let content, _) = items[index] {
                items[index] = .message(
                    id: id, role: role, content: content, isComplete: true)
            }
        }
        currentAssistantId = nil
        state = .error(message)
    }
}
