import Foundation

// Flat, Swift-friendly records mirroring the UniFFI boundary in dokk-core.
// TODO(m2): once `make ffi` generates bindings into apple/Shared/Bindings/,
// a DokkCoreBridge (wrapping DokkController) will implement this protocol and
// these mirrored types will be replaced by the generated ones.

public struct DokkModel: Identifiable, Hashable, Sendable {
    public let id: String
    public let name: String
    /// Mirror-only field: `DokkModel.provider` will be mapped or dropped when
    /// the generated UniFFI bindings arrive (Lane 1.5).
    public let provider: String

    public init(id: String, name: String, provider: String) {
        self.id = id
        self.name = name
        self.provider = provider
    }
}

public struct DokkChat: Identifiable, Hashable, Sendable {
    public let id: String
    public let title: String
    public let updatedAt: Date

    public init(id: String, title: String, updatedAt: Date) {
        self.id = id
        self.title = title
        self.updatedAt = updatedAt
    }
}

public struct DokkMessage: Identifiable, Hashable, Sendable {
    public let id: String
    public let role: String
    public var content: String
    public let timestamp: Date

    public init(id: String, role: String, content: String, timestamp: Date) {
        self.id = id
        self.role = role
        self.content = content
        self.timestamp = timestamp
    }
}

public enum DokkStreamEvent: Hashable, Sendable {
    case delta(String)
    case tool(name: String)
    case citation(title: String, url: String)
    case done
}

/// The async surface the UI needs from the Rust core. Everything flows through
/// this protocol so views never depend on FFI specifics.
public protocol DokkBridgeProtocol: Sendable {
    func fetchModels() async -> [DokkModel]
    func fetchChats() async -> [DokkChat]
    func fetchMessages(chatId: String) async -> [DokkMessage]
    func send(prompt: String, chatId: String, modelId: String) async -> AsyncStream<DokkStreamEvent>
}

/// In-memory stand-in used until the UniFFI bindings are wired up in Milestone 2.
// TODO(m2): replace with a bridge over the DokkCore generated bindings.
public struct MockDokkBridge: DokkBridgeProtocol {
    public init() {}

    public func fetchModels() async -> [DokkModel] {
        // Rocket-server Open WebUI workspace model ids (see CLAUDE.md).
        [
            DokkModel(id: "qwen3.8-max", name: "Qwen 3.8 Max", provider: "open-webui"),
            DokkModel(id: "qwen3.8-flash", name: "Qwen 3.8 Flash", provider: "open-webui"),
            DokkModel(id: "deepseek-v4.1-flash", name: "DeepSeek V4.1 Flash", provider: "open-webui"),
        ]
    }

    public func fetchChats() async -> [DokkChat] {
        [
            DokkChat(id: "chat-1", title: "Quarterly planning", updatedAt: Date(timeIntervalSince1970: 1_734_000_000)),
            DokkChat(id: "chat-2", title: "Rust UniFFI questions", updatedAt: Date(timeIntervalSince1970: 1_733_900_000)),
            DokkChat(id: "chat-3", title: "Inbox triage rules", updatedAt: Date(timeIntervalSince1970: 1_733_800_000)),
        ]
    }

    public func fetchMessages(chatId: String) async -> [DokkMessage] {
        [
            DokkMessage(
                id: "\(chatId)-m1",
                role: "user",
                content: "Summarize where the Dokk project stands.",
                timestamp: Date(timeIntervalSince1970: 1_734_000_000)
            ),
            DokkMessage(
                id: "\(chatId)-m2",
                role: "assistant",
                content: "Dokk is a native macOS + iOS AI workspace sharing one Rust core. "
                    + "This reply is canned data from MockDokkBridge.",
                timestamp: Date(timeIntervalSince1970: 1_734_000_060)
            ),
        ]
    }

    public func send(prompt: String, chatId: String, modelId: String) async -> AsyncStream<DokkStreamEvent> {
        AsyncStream { continuation in
            let reply = "Mock reply to \"\(prompt)\": real streaming responses arrive "
                + "through the UniFFI bridge in Milestone 2."
            let task = Task {
                for word in reply.split(separator: " ") {
                    guard !Task.isCancelled else {
                        continuation.finish()
                        return
                    }
                    continuation.yield(.delta("\(word) "))
                    do {
                        try await Task.sleep(nanoseconds: 40_000_000)
                    } catch {
                        continuation.finish()
                        return
                    }
                }
                // Cancellation via onTermination must stop all further yields,
                // including the trailing tool/citation/done events.
                guard !Task.isCancelled else {
                    continuation.finish()
                    return
                }
                continuation.yield(.tool(name: "web.search"))
                guard !Task.isCancelled else {
                    continuation.finish()
                    return
                }
                continuation.yield(.citation(title: "Dokk docs", url: "https://example.com/docs"))
                guard !Task.isCancelled else {
                    continuation.finish()
                    return
                }
                continuation.yield(.done)
                continuation.finish()
            }
            continuation.onTermination = { _ in task.cancel() }
        }
    }
}
