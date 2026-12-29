import DokkCore
import Foundation

/// The async surface the UI needs from the Rust core. Everything flows through
/// this protocol so views never depend on FFI specifics directly.
///
/// Model types (`DokkModel`, `DokkChat`, `DokkMessage`) are the generated
/// UniFFI records from `DokkCore`; they supersede the old hand-written mirrors
/// (removed in Lane 1.5a).
public protocol DokkBridgeProtocol: Sendable {
    func fetchModels() async -> [DokkModel]
    func fetchChats() async -> [DokkChat]
    func fetchMessages(chatId: String) async -> [DokkMessage]
    func send(prompt: String, chatId: String, modelId: String) async -> AsyncStream<DokkStreamEvent>
}

/// Stream events delivered during a completion. This stays hand-written until
/// Lane 1.4 exports the real-time event enum through UniFFI.
public enum DokkStreamEvent: Hashable, Sendable {
    case delta(String)
    case tool(name: String)
    case citation(title: String, url: String)
    case done
}

/// In-memory stand-in used until the UniFFI bindings are fully wired.
/// Constructs generated `DokkModel`, `DokkChat`, and `DokkMessage` types
/// so the UI stack compiles and tests run without the real bridge.
public struct MockDokkBridge: DokkBridgeProtocol {
    public init() {}

    public func fetchModels() async -> [DokkModel] {
        // Rocket-server Open WebUI workspace model ids (see docs/agents/_playbook.md).
        [
            DokkModel(id: "qwen3.8-max", name: "Qwen 3.8 Max"),
            DokkModel(id: "qwen3.8-flash", name: "Qwen 3.8 Flash"),
            DokkModel(id: "deepseek-v4.1-flash", name: "DeepSeek V4.1 Flash"),
        ]
    }

    public func fetchChats() async -> [DokkChat] {
        [
            DokkChat(id: "chat-1", title: "Quarterly planning", updatedAtUnixMs: 1_734_000_000_000),
            DokkChat(id: "chat-2", title: "Rust UniFFI questions", updatedAtUnixMs: 1_733_900_000_000),
            DokkChat(id: "chat-3", title: "Inbox triage rules", updatedAtUnixMs: 1_733_800_000_000),
        ]
    }

    public func fetchMessages(chatId: String) async -> [DokkMessage] {
        [
            DokkMessage(
                id: "\(chatId)-m1",
                role: "user",
                content: "Summarize where the Dokk project stands.",
                timestampUnixS: 1_734_000_000,
                model: nil
            ),
            DokkMessage(
                id: "\(chatId)-m2",
                role: "assistant",
                content: "Dokk is a native macOS + iOS AI workspace sharing one Rust core. "
                    + "This reply is canned data from MockDokkBridge.",
                timestampUnixS: 1_734_000_060,
                model: "deepseek-v4.1-flash"
            ),
        ]
    }

    public func send(prompt: String, chatId: String, modelId: String) async -> AsyncStream<DokkStreamEvent> {
        AsyncStream { continuation in
            let reply =
                "Mock reply to \"\(prompt)\": real streaming responses arrive "
                + "through the UniFFI bridge in a future lane."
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
