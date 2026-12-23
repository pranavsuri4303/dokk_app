import Combine
import Foundation

/// View model driving the chat list and message stream. It talks only to
/// `DokkBridgeProtocol`, so it is unaffected when MockDokkBridge is swapped
/// for the real UniFFI-backed bridge.
@MainActor
public final class ChatListModel: ObservableObject {
    public enum LoadState: Equatable {
        case idle
        case loading
        case loaded
        case failed(message: String)
    }

    @Published public private(set) var state: LoadState = .idle
    @Published public private(set) var chats: [DokkChat] = []
    @Published public private(set) var models: [DokkModel] = []
    @Published public private(set) var messages: [DokkMessage] = []
    @Published public private(set) var isStreaming = false
    @Published public var draft: String = ""

    private let bridge: any DokkBridgeProtocol

    public init(bridge: any DokkBridgeProtocol) {
        self.bridge = bridge
    }

    public func load() async {
        state = .loading
        async let chatsTask = bridge.fetchChats()
        async let modelsTask = bridge.fetchModels()
        let (fetchedChats, fetchedModels) = await (chatsTask, modelsTask)
        chats = fetchedChats
        models = fetchedModels
        state = fetchedChats.isEmpty ? .failed(message: "No chats returned by the core.") : .loaded
    }

    /// The model used when sending a prompt; first available, else a placeholder.
    public var activeModelId: String { models.first?.id ?? "default" }

    public func open(_ chat: DokkChat) async {
        messages = await bridge.fetchMessages(chatId: chat.id)
    }

    /// Streams the assistant reply for `draft` into the message list.
    public func send(chatId: String, modelId: String) async {
        let prompt = draft.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !prompt.isEmpty, !isStreaming else { return }
        draft = ""

        let now = Date()
        messages.append(DokkMessage(id: UUID().uuidString, role: "user", content: prompt, timestamp: now))
        let assistantID = UUID().uuidString
        messages.append(DokkMessage(id: assistantID, role: "assistant", content: "", timestamp: now))

        isStreaming = true
        let stream = await bridge.send(prompt: prompt, chatId: chatId, modelId: modelId)
        for await event in stream {
            guard let index = messages.firstIndex(where: { $0.id == assistantID }) else { continue }
            switch event {
            case .delta(let text):
                messages[index].content += text
            case .tool(let name):
                messages[index].content += "\n[tool] \(name)"
            case .citation(let title, _):
                messages[index].content += "\n[citation] \(title)"
            case .done:
                break
            }
        }
        isStreaming = false
    }
}
