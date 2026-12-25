import DokkCore
import Foundation

@testable import DokkShared

struct EmptyBridge: DokkBridgeProtocol {
    func fetchModels() async -> [DokkModel] { [] }
    func fetchChats() async -> [DokkChat] { [] }
    func fetchMessages(chatId: String) async -> [DokkMessage] { [] }
    func send(
        prompt: String, chatId: String, modelId: String
    ) async -> AsyncStream<DokkShared.DokkStreamEvent> {
        AsyncStream { $0.finish() }
    }
}

/// Bridge whose `fetchMessages` for `gatedChatId` blocks until the test
/// releases it, letting tests deterministically interleave chat switches.
final class GatedMessagesBridge: DokkBridgeProtocol, @unchecked Sendable {
    let gatedChatId: String
    let chatA: DokkChat
    let chatB: DokkChat
    let messagesByChat: [String: [DokkMessage]]

    let startedStream: AsyncStream<Void>
    private let started: AsyncStream<Void>.Continuation
    private let releasedStream: AsyncStream<Void>
    private let released: AsyncStream<Void>.Continuation

    init(
        gatedChatId: String,
        chatA: DokkChat,
        chatB: DokkChat,
        messagesByChat: [String: [DokkMessage]]
    ) {
        self.gatedChatId = gatedChatId
        self.chatA = chatA
        self.chatB = chatB
        self.messagesByChat = messagesByChat
        (startedStream, started) = AsyncStream<Void>.makeStream()
        (releasedStream, released) = AsyncStream<Void>.makeStream()
    }

    func release() {
        released.yield()
    }

    func fetchModels() async -> [DokkModel] { [] }
    func fetchChats() async -> [DokkChat] { [chatA, chatB] }

    func fetchMessages(chatId: String) async -> [DokkMessage] {
        if chatId == gatedChatId {
            started.yield()
            for await _ in releasedStream { break }
        }
        return messagesByChat[chatId] ?? []
    }

    func send(
        prompt: String, chatId: String, modelId: String
    ) async -> AsyncStream<DokkShared.DokkStreamEvent> {
        AsyncStream { $0.finish() }
    }
}

/// Bridge whose first `fetchChats` call blocks on an explicit gate (ignoring
/// task cancellation, like a slow transport), so re-entry loading can be raced.
final class GatedLoadBridge: DokkBridgeProtocol, @unchecked Sendable {
    let chats: [DokkChat]
    let startedStream: AsyncStream<Void>
    private let started: AsyncStream<Void>.Continuation

    private let lock = NSLock()
    private var calls = 0
    private var isReleased = false
    private var releaseContinuation: CheckedContinuation<Void, Never>?

    init(chats: [DokkChat]) {
        self.chats = chats
        (startedStream, started) = AsyncStream<Void>.makeStream()
    }

    var fetchChatsCallCount: Int {
        lock.lock()
        defer { lock.unlock() }
        return calls
    }

    func releaseFirstFetch() {
        lock.lock()
        isReleased = true
        let continuation = releaseContinuation
        releaseContinuation = nil
        lock.unlock()
        continuation?.resume()
    }

    func fetchModels() async -> [DokkModel] { [] }

    private func registerCall() -> Int {
        lock.lock()
        defer { lock.unlock() }
        calls += 1
        return calls
    }

    func fetchChats() async -> [DokkChat] {
        let call = registerCall()
        if call == 1 {
            started.yield()
            await withCheckedContinuation { (continuation: CheckedContinuation<Void, Never>) in
                lock.lock()
                if isReleased {
                    lock.unlock()
                    continuation.resume()
                } else {
                    releaseContinuation = continuation
                    lock.unlock()
                }
            }
        }
        return chats
    }

    func fetchMessages(chatId: String) async -> [DokkMessage] { [] }

    func send(
        prompt: String, chatId: String, modelId: String
    ) async -> AsyncStream<DokkShared.DokkStreamEvent> {
        AsyncStream { $0.finish() }
    }
}

final class MemorySessionStore: DokkSessionStore, @unchecked Sendable {
    var blob: String?
    func load() -> String? { blob }
    func save(blob: String) { self.blob = blob }
    func clear() { blob = nil }
}

func makeChat(id: String, title: String, updatedAtUnixMs: Int64) -> DokkChat {
    DokkChat(id: id, title: title, updatedAtUnixMs: updatedAtUnixMs)
}

func makeMessage(
    id: String, role: String, content: String, timestampUnixS: Int64
) -> DokkMessage {
    DokkMessage(
        id: id, role: role, content: content, timestampUnixS: timestampUnixS,
        model: nil)
}
