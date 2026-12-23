import DokkCore
import Foundation
import Observation

/// View model driving the chat list and message stream. It talks only to
/// `DokkBridgeProtocol`, so it is unaffected when MockDokkBridge is swapped
/// for the real UniFFI-backed bridge (DokkCoreBridge, Lane 1.5b).
@MainActor
@Observable
public final class ChatListModel {
    public enum LoadState: Equatable {
        case idle
        case loading
        case loaded
        case failed(message: String)
    }

    public private(set) var state: LoadState = .idle
    public private(set) var chats: [DokkChat] = []
    public private(set) var models: [DokkModel] = []
    public private(set) var messages: [DokkMessage] = []
    public private(set) var messageState: LoadState = .idle
    public private(set) var isStreaming = false
    public var draft: String = ""

    private let bridge: any DokkBridgeProtocol

    /// The chat whose messages are currently on screen. Used to discard stale
    /// `open` results when the user switches chats mid-load.
    private var activeChatId: String?

    private var loadTask: Task<Void, Never>?
    private var loadToken: UUID?
    private var reloadToken: UUID?
    private var openGeneration = 0
    private var sendTask: Task<Void, Never>?
    private var sendToken: UUID?

    public init(bridge: any DokkBridgeProtocol) {
        self.bridge = bridge
    }

    public func load() async {
        let token = UUID()
        loadToken = token
        state = .loading

        async let chatsTask = bridge.fetchChats()
        async let modelsTask = bridge.fetchModels()
        let (fetchedChats, fetchedModels) = await (chatsTask, modelsTask)

        guard !Task.isCancelled, loadToken == token else {
            if loadToken == token {
                loadToken = nil
                state = .idle
            }
            return
        }
        chats = fetchedChats
        models = fetchedModels
        loadToken = nil
        // An empty chat list is a valid empty state, never a failure.
        state = .loaded
    }

    /// Cancels a refresh started by `reload()` and resets a loading state
    /// synchronously so a re-entering view can trigger a fresh load immediately.
    public func cancelLoad() {
        loadTask?.cancel()
        loadTask = nil
        reloadToken = nil
        if state == .loading {
            loadToken = nil
            state = .idle
        }
    }

    /// Starts a cancellable refresh, used by the error-state Retry action.
    public func reload() {
        loadTask?.cancel()
        let token = UUID()
        reloadToken = token
        let task = Task { [weak self] in
            _ = await self?.load()
            guard let self, self.reloadToken == token else { return }
            self.reloadToken = nil
            self.loadTask = nil
        }
        loadTask = task
    }

    /// The model used when sending a prompt; first available, else a placeholder.
    public var activeModelId: String { models.first?.id ?? "default" }

    public func open(_ chat: DokkChat) async {
        // Switching chats must never leave the previous chat's messages on
        // screen or keep streaming a reply into the previous conversation.
        cancelSend()
        openGeneration &+= 1
        let generation = openGeneration
        activeChatId = chat.id
        messages = []
        messageState = .loading

        let fetched = await bridge.fetchMessages(chatId: chat.id)

        // Discard results that missed their window (chat switched, a newer
        // open started, or the loading task was cancelled while fetching).
        guard !Task.isCancelled, activeChatId == chat.id, openGeneration == generation else { return }
        messages = fetched
        messageState = .loaded
    }

    /// Cancels any in-flight reply stream and resets streaming state. Called on
    /// view disappear and whenever the user switches chats.
    public func cancelSend() {
        sendTask?.cancel()
        sendTask = nil
        sendToken = nil
        isStreaming = false
    }

    /// Streams the assistant reply for `draft` into the message list. The task
    /// is stored so it can be cancelled by `cancelSend()`.
    public func send(chatId: String, modelId: String) {
        let prompt = draft.trimmingCharacters(in: .whitespacesAndNewlines)
        // Sending is only valid once the active chat's history has loaded, and
        // only for that active chat: an in-flight `open` or a just-appeared
        // new chat view would otherwise race the stale message array.
        guard !prompt.isEmpty, !isStreaming, messageState == .loaded,
            activeChatId == nil || activeChatId == chatId
        else { return }
        draft = ""

        let now = Int64(Date().timeIntervalSince1970)
        messages.append(
            DokkMessage(id: UUID().uuidString, role: "user", content: prompt, timestampUnixS: now, model: nil)
        )
        let assistantID = UUID().uuidString
        messages.append(
            DokkMessage(id: assistantID, role: "assistant", content: "", timestampUnixS: now, model: nil))

        let token = UUID()
        sendToken = token
        isStreaming = true
        let task = Task { [weak self] in
            _ = await self?.streamReply(
                prompt: prompt,
                chatId: chatId,
                modelId: modelId,
                assistantID: assistantID,
                token: token
            )
        }
        sendTask = task
    }

    private func streamReply(
        prompt: String,
        chatId: String,
        modelId: String,
        assistantID: String,
        token: UUID
    ) async {
        defer {
            // Only the owning send may clear state; a cancelled predecessor
            // must not clobber a newer send started after `cancelSend()`.
            if sendToken == token {
                sendToken = nil
                sendTask = nil
                isStreaming = false
            }
        }

        let stream = await bridge.send(prompt: prompt, chatId: chatId, modelId: modelId)
        guard !Task.isCancelled, activeChatId == nil || activeChatId == chatId else { return }

        streamLoop: for await event in stream {
            guard !Task.isCancelled else { break }
            guard activeChatId == nil || activeChatId == chatId else { break }
            guard let index = messages.firstIndex(where: { $0.id == assistantID }) else { break }
            switch event {
            case .delta(let text):
                messages[index].content += text
            case .tool(let name):
                messages[index].content += "\n[tool] \(name)"
            case .citation(let title, _):
                messages[index].content += "\n[citation] \(title)"
            case .done:
                break streamLoop
            }
        }
    }
}
