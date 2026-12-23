import DokkCore
import Foundation
import Observation

/// View model driving the chat list, message stream, and session lifecycle.
/// It talks only to `DokkBridgeProtocol` for data access and to `DokkController`
/// directly for login/logout (the frozen protocol does not carry auth methods).
@MainActor
@Observable
public final class ChatListModel {
    public enum LoadState: Equatable {
        case idle
        case loading
        case loaded
        case failed(message: String)
    }

    public enum AuthState: Equatable {
        case signedOut
        case signingIn(approveUrl: String)
        case signedIn
        case expired
        case loginError(String)
    }

    public private(set) var state: LoadState = .idle
    public private(set) var chats: [DokkChat] = []
    public private(set) var models: [DokkModel] = []
    public private(set) var messages: [DokkMessage] = []
    public private(set) var messageState: LoadState = .idle
    public private(set) var isStreaming = false
    public var draft: String = ""

    /// Session lifecycle state, driven by `DokkController.loginState()`.
    /// Setter is internal so SignInView can reset to `.signedOut` on retry.
    public internal(set) var authState: AuthState = .signedOut

    private let bridge: any DokkBridgeProtocol
    private let controller: DokkController?

    /// The chat whose messages are currently on screen. Used to discard stale
    /// `open` results when the user switches chats mid-load.
    private var activeChatId: String?

    private var loadTask: Task<Void, Never>?
    private var loadToken: UUID?
    private var reloadToken: UUID?
    private var openGeneration = 0
    private var sendTask: Task<Void, Never>?
    private var sendToken: UUID?

    private var loginPollTask: Task<Void, Never>?

    public init(bridge: any DokkBridgeProtocol, controller: DokkController? = nil) {
        self.bridge = bridge
        self.controller = controller
        // Flow state only; a stored session is restored below (the root view
        // gates ChatListView — and its load() — behind signedIn).
        authState = Self.mapLoginState(controller?.loginState() ?? .notStarted)
        if let controller {
            Task { @MainActor [weak self] in
                // loginState is NotStarted between launches; without this
                // every relaunch demands re-login despite a stored session.
                guard let self, self.authState == .signedOut,
                    (try? await controller.currentSession()) != nil
                else { return }
                self.authState = .signedIn
            }
        }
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

    // MARK: - Session lifecycle

    /// Kick off the PKCE login flow. Opens the approval URL in the system
    /// browser and polls `loginState()` until resolved.
    public func startLogin() async {
        guard let c = controller else {
            authState = .loginError("No controller available")
            return
        }
        do {
            try c.login()
            let prompt = try await c.loginPrompt()
            authState = .signingIn(approveUrl: prompt.approveUrl)
        } catch {
            authState = .loginError(error.localizedDescription)
            return
        }
        // Poll until the loopback callback completes the flow.
        loginPollTask?.cancel()
        let task = Task { [weak self] in
            guard let self else { return }
            while !Task.isCancelled {
                guard let ctrl = self.controller else { break }
                let raw = ctrl.loginState()
                switch raw {
                case .approved:
                    self.authState = .signedIn
                    await self.load()
                    return
                case .failed:
                    self.authState = .expired
                    return
                case .pending:
                    break  // keep polling
                case .notStarted:
                    break
                }
                try? await Task.sleep(nanoseconds: 1_000_000_000)
            }
        }
        loginPollTask = task
    }

    /// Re-check the current login state from the controller.
    public func refreshAuthState() {
        authState = Self.mapLoginState(controller?.loginState() ?? .notStarted)
    }

    /// Sign out, clear credentials, and reset to the signed-out view.
    public func signOut() async {
        loginPollTask?.cancel()
        loginPollTask = nil
        do {
            try await controller?.logout()
        } catch {
            // Proceed even if logout fails — clear local state anyway.
        }
        authState = .signedOut
        chats = []
        models = []
        messages = []
        state = .idle
    }

    /// Translate the generated `DokkLoginState` into the view-model's auth state.
    private static func mapLoginState(_ raw: DokkLoginState) -> AuthState {
        switch raw {
        case .notStarted, .pending: return .signedOut
        case .approved: return .signedIn
        case .failed: return .expired
        }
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
