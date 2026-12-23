import DokkCore
import Foundation
import XCTest

@testable import DokkShared

// MARK: - Stubs

private struct EmptyBridge: DokkBridgeProtocol {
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
/// releases it, letting us deterministically interleave chat switches.
private final class GatedMessagesBridge: DokkBridgeProtocol, @unchecked Sendable {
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
private final class GatedLoadBridge: DokkBridgeProtocol, @unchecked Sendable {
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

// MARK: - Helpers

private func makeChat(id: String, title: String, updatedAtUnixMs: Int64) -> DokkChat {
    DokkChat(id: id, title: title, updatedAtUnixMs: updatedAtUnixMs)
}

private func makeMessage(id: String, role: String, content: String, timestampUnixS: Int64) -> DokkMessage {
    DokkMessage(id: id, role: role, content: content, timestampUnixS: timestampUnixS, model: nil)
}

// MARK: - Tests

final class ChatListModelTests: XCTestCase {
    @MainActor
    func testEmptyChatListIsLoadedEmptyStateNotFailure() async {
        let model = ChatListModel(bridge: EmptyBridge())

        await model.load()

        XCTAssertEqual(model.state, .loaded)
        XCTAssertTrue(model.chats.isEmpty)
    }

    @MainActor
    func testSwitchingChatsIgnoresStaleOpenResult() async throws {
        let chatA = makeChat(id: "chat-a", title: "A", updatedAtUnixMs: 1)
        let chatB = makeChat(id: "chat-b", title: "B", updatedAtUnixMs: 2)
        let messageA = makeMessage(id: "a1", role: "assistant", content: "from A", timestampUnixS: 1)
        let messageB = makeMessage(id: "b1", role: "assistant", content: "from B", timestampUnixS: 2)
        let bridge = GatedMessagesBridge(
            gatedChatId: chatA.id,
            chatA: chatA,
            chatB: chatB,
            messagesByChat: [chatA.id: [messageA], chatB.id: [messageB]]
        )
        let model = ChatListModel(bridge: bridge)

        let openA = Task { await model.open(chatA) }
        var iterator = bridge.startedStream.makeAsyncIterator()
        let started: Void? = await iterator.next()
        XCTAssertNotNil(started)

        // Switch to B while A's fetch is still blocked in the bridge.
        await model.open(chatB)
        XCTAssertEqual(model.messages, [messageB])
        XCTAssertEqual(model.messageState, .loaded)

        // Let A's stale result arrive; it must be discarded.
        bridge.release()
        await openA.value

        XCTAssertEqual(model.messages, [messageB])
        XCTAssertEqual(model.messageState, .loaded)
    }

    @MainActor
    func testOpenClearsPreviousChatMessagesImmediately() async {
        let chatA = makeChat(id: "chat-a", title: "A", updatedAtUnixMs: 1)
        let chatB = makeChat(id: "chat-b", title: "B", updatedAtUnixMs: 2)
        let bridge = GatedMessagesBridge(
            gatedChatId: chatB.id,
            chatA: chatA,
            chatB: chatB,
            messagesByChat: [
                chatA.id: [makeMessage(id: "a1", role: "user", content: "A", timestampUnixS: 1)],
                chatB.id: [makeMessage(id: "b1", role: "user", content: "B", timestampUnixS: 1)],
            ]
        )
        let model = ChatListModel(bridge: bridge)

        await model.open(chatA)
        XCTAssertEqual(model.messages.map(\.id), ["a1"])

        // B's open starts; messages from A must be gone before B resolves.
        let openB = Task { await model.open(chatB) }
        var iterator = bridge.startedStream.makeAsyncIterator()
        let started: Void? = await iterator.next()
        XCTAssertNotNil(started)
        XCTAssertTrue(model.messages.isEmpty)
        XCTAssertEqual(model.messageState, .loading)

        bridge.release()
        await openB.value
        XCTAssertEqual(model.messages.map(\.id), ["b1"])
        XCTAssertEqual(model.messageState, .loaded)
    }

    @MainActor
    func testSendDuringMessageLoadIsRejected() async {
        let chatA = makeChat(id: "chat-a", title: "A", updatedAtUnixMs: 1)
        let chatB = makeChat(id: "chat-b", title: "B", updatedAtUnixMs: 2)
        let fetchedMessage = makeMessage(id: "a1", role: "user", content: "from server", timestampUnixS: 1)
        let bridge = GatedMessagesBridge(
            gatedChatId: chatA.id,
            chatA: chatA,
            chatB: chatB,
            messagesByChat: [chatA.id: [fetchedMessage]]
        )
        let model = ChatListModel(bridge: bridge)
        await model.load()

        let open = Task { await model.open(chatA) }
        var iterator = bridge.startedStream.makeAsyncIterator()
        let started: Void? = await iterator.next()
        XCTAssertNotNil(started)
        XCTAssertEqual(model.messageState, .loading)

        // A send while history is still loading must be rejected rather than
        // racing the in-flight fetch.
        model.draft = "typed while loading"
        model.send(chatId: chatA.id, modelId: model.activeModelId)
        XCTAssertFalse(model.isStreaming)
        XCTAssertEqual(model.draft, "typed while loading")
        XCTAssertTrue(model.messages.isEmpty)

        bridge.release()
        await open.value
        XCTAssertEqual(model.messageState, .loaded)
        XCTAssertEqual(model.messages, [fetchedMessage])
        XCTAssertFalse(model.isStreaming)
    }

    @MainActor
    func testCancelledLoadReentryReloadsAndStaleLoadDoesNotClobber() async {
        let chat = makeChat(id: "chat-1", title: "Chat", updatedAtUnixMs: 1)
        let bridge = GatedLoadBridge(chats: [chat])
        let model = ChatListModel(bridge: bridge)

        let firstLoad = Task { await model.load() }
        var iterator = bridge.startedStream.makeAsyncIterator()
        let started: Void? = await iterator.next()
        XCTAssertNotNil(started)
        XCTAssertEqual(model.state, .loading)

        // View disappears: structured task is cancelled and cancelLoad resets
        // the state synchronously so re-entry can start a fresh load.
        firstLoad.cancel()
        model.cancelLoad()
        XCTAssertEqual(model.state, .idle)

        // Re-entry: ChatListView's `.task` now gates on `state != .loaded`.
        await model.load()
        XCTAssertEqual(model.state, .loaded)
        XCTAssertEqual(model.chats, [chat])
        XCTAssertEqual(bridge.fetchChatsCallCount, 2)

        // The cancelled first load resumes later and must not clobber state.
        bridge.releaseFirstFetch()
        await firstLoad.value
        XCTAssertEqual(model.state, .loaded)
        XCTAssertEqual(model.chats, [chat])
    }

    @MainActor
    func testSendForDifferentChatThanActiveIsRejected() async {
        let chatA = makeChat(id: "chat-a", title: "A", updatedAtUnixMs: 1)
        let chatB = makeChat(id: "chat-b", title: "B", updatedAtUnixMs: 2)
        let messageA = makeMessage(id: "a1", role: "user", content: "from A", timestampUnixS: 1)
        let bridge = GatedMessagesBridge(
            gatedChatId: "unrelated",
            chatA: chatA,
            chatB: chatB,
            messagesByChat: [chatA.id: [messageA]]
        )
        let model = ChatListModel(bridge: bridge)
        await model.load()
        await model.open(chatA)
        XCTAssertEqual(model.messageState, .loaded)
        XCTAssertEqual(model.messages, [messageA])

        // New chat view appeared before its `.task` called open(chatB):
        // activeChatId is still A and messageState is still `.loaded`, but a
        // send for B must be rejected without touching messages or draft.
        model.draft = "hello for B"
        model.send(chatId: chatB.id, modelId: model.activeModelId)
        XCTAssertFalse(model.isStreaming)
        XCTAssertEqual(model.draft, "hello for B")
        XCTAssertEqual(model.messages, [messageA])
    }

    @MainActor
    func testCancelSendStopsStreamingAndResetsState() async throws {
        let model = ChatListModel(bridge: MockDokkBridge())
        await model.load()
        let chat = try XCTUnwrap(model.chats.first)
        await model.open(chat)

        model.draft = "hello"
        model.send(chatId: chat.id, modelId: model.activeModelId)
        XCTAssertTrue(model.isStreaming)

        try? await Task.sleep(nanoseconds: 70_000_000)
        let contentAtCancel = model.messages.last?.content ?? ""
        XCTAssertFalse(contentAtCancel.isEmpty)

        model.cancelSend()
        XCTAssertFalse(model.isStreaming)
        XCTAssertEqual(model.draft, "")

        try? await Task.sleep(nanoseconds: 150_000_000)
        XCTAssertEqual(model.messages.last?.content, contentAtCancel)
    }

    func testMockBridgeUsesRocketServerModelIds() async {
        let models = await MockDokkBridge().fetchModels()
        XCTAssertEqual(
            models.map(\.id),
            ["qwen3.8-max", "qwen3.8-flash", "deepseek-v4.1-flash"]
        )
    }

    @MainActor
    func testStoredSessionRestoresSignedInOnLoad() async throws {
        let store = MemorySessionStore()
        store.blob = """
            {"version":1,"tokens":{"session_id":"s1","access_token":"t1",\
            "expires_at_unix_ms":4102444800000,\
            "refresh_expires_at_unix_ms":4102444800000}}
            """
        let controller = try DokkController.withSession(
            serverUrl: "https://example.invalid", store: store)
        let model = ChatListModel(bridge: EmptyBridge(), controller: controller)
        await model.load()
        // The init probe is a separate MainActor task; give it time to land.
        for _ in 0..<40 where model.authState != .signedIn {
            try? await Task.sleep(nanoseconds: 25_000_000)
        }
        XCTAssertEqual(model.authState, .signedIn)

        let empty = ChatListModel(
            bridge: EmptyBridge(),
            controller: try DokkController.withSession(
                serverUrl: "https://example.invalid", store: MemorySessionStore()))
        await empty.load()
        XCTAssertEqual(empty.authState, .signedOut)
    }
}

private final class MemorySessionStore: DokkSessionStore, @unchecked Sendable {
    var blob: String?
    func load() -> String? { blob }
    func save(blob: String) { self.blob = blob }
    func clear() { blob = nil }
}
