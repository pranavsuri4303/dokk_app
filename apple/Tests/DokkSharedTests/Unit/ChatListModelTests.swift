import DokkCore
import Foundation
import Testing

@testable import DokkShared

@Suite("ChatListModel", .tags(.unit))
struct ChatListModelTests {
    @Test
    @MainActor
    func load_emptyChatList_landsLoadedEmpty() async {
        let model = ChatListModel(bridge: EmptyBridge())

        await model.load()

        #expect(model.state == .loaded)
        #expect(model.chats.isEmpty)
    }

    @Test
    @MainActor
    func open_switchesChats_discardsStaleOpenResult() async {
        let chatA = makeChat(id: "chat-a", title: "A", updatedAtUnixMs: 1)
        let chatB = makeChat(id: "chat-b", title: "B", updatedAtUnixMs: 2)
        let messageA = makeMessage(
            id: "a1", role: "assistant", content: "from A", timestampUnixS: 1)
        let messageB = makeMessage(
            id: "b1", role: "assistant", content: "from B", timestampUnixS: 2)
        let bridge = GatedMessagesBridge(
            gatedChatId: chatA.id,
            chatA: chatA,
            chatB: chatB,
            messagesByChat: [chatA.id: [messageA], chatB.id: [messageB]]
        )
        let model = ChatListModel(bridge: bridge)

        let openA = Task { await model.open(chatA) }
        await waitForGate(bridge.startedStream)

        // Switch to B while A's fetch is still blocked in the bridge.
        await model.open(chatB)
        #expect(model.messages == [messageB])
        #expect(model.messageState == .loaded)

        // Let A's stale result arrive; it must be discarded.
        bridge.release()
        await openA.value

        #expect(model.messages == [messageB])
        #expect(model.messageState == .loaded)
    }

    @Test
    @MainActor
    func open_newChatWhileMessagesVisible_clearsPreviousMessages() async {
        let chatA = makeChat(id: "chat-a", title: "A", updatedAtUnixMs: 1)
        let chatB = makeChat(id: "chat-b", title: "B", updatedAtUnixMs: 2)
        let bridge = GatedMessagesBridge(
            gatedChatId: chatB.id,
            chatA: chatA,
            chatB: chatB,
            messagesByChat: [
                chatA.id: [
                    makeMessage(id: "a1", role: "user", content: "A", timestampUnixS: 1)
                ],
                chatB.id: [
                    makeMessage(id: "b1", role: "user", content: "B", timestampUnixS: 1)
                ],
            ]
        )
        let model = ChatListModel(bridge: bridge)

        await model.open(chatA)
        #expect(model.messages.map(\.id) == ["a1"])

        // B's open starts; messages from A must be gone before B resolves.
        let openB = Task { await model.open(chatB) }
        await waitForGate(bridge.startedStream)
        #expect(model.messages.isEmpty)
        #expect(model.messageState == .loading)

        bridge.release()
        await openB.value
        #expect(model.messages.map(\.id) == ["b1"])
        #expect(model.messageState == .loaded)
    }

    @Test
    @MainActor
    func send_messageLoadInFlight_rejectsSendAndKeepsDraft() async {
        let chatA = makeChat(id: "chat-a", title: "A", updatedAtUnixMs: 1)
        let chatB = makeChat(id: "chat-b", title: "B", updatedAtUnixMs: 2)
        let fetchedMessage = makeMessage(
            id: "a1", role: "user", content: "from server", timestampUnixS: 1)
        let bridge = GatedMessagesBridge(
            gatedChatId: chatA.id,
            chatA: chatA,
            chatB: chatB,
            messagesByChat: [chatA.id: [fetchedMessage]]
        )
        let model = ChatListModel(bridge: bridge)
        await model.load()

        let open = Task { await model.open(chatA) }
        await waitForGate(bridge.startedStream)
        #expect(model.messageState == .loading)

        // A send while history is still loading must be rejected rather than
        // racing the in-flight fetch.
        model.draft = "typed while loading"
        model.send(chatId: chatA.id, modelId: model.activeModelId)
        #expect(!model.isStreaming)
        #expect(model.draft == "typed while loading")
        #expect(model.messages.isEmpty)

        bridge.release()
        await open.value
        #expect(model.messageState == .loaded)
        #expect(model.messages == [fetchedMessage])
        #expect(!model.isStreaming)
    }

    @Test
    @MainActor
    func load_cancelledAndReentered_discardsStaleLoadResult() async {
        let chat = makeChat(id: "chat-1", title: "Chat", updatedAtUnixMs: 1)
        let bridge = GatedLoadBridge(chats: [chat])
        let model = ChatListModel(bridge: bridge)

        let firstLoad = Task { await model.load() }
        await waitForGate(bridge.startedStream)
        #expect(model.state == .loading)

        // View disappears: structured task is cancelled and cancelLoad resets
        // the state synchronously so re-entry can start a fresh load.
        firstLoad.cancel()
        model.cancelLoad()
        #expect(model.state == .idle)

        // Re-entry: ChatListView's `.task` now gates on `state != .loaded`.
        await model.load()
        #expect(model.state == .loaded)
        #expect(model.chats == [chat])
        #expect(bridge.fetchChatsCallCount == 2)

        // The cancelled first load resumes later and must not clobber state.
        bridge.releaseFirstFetch()
        await firstLoad.value
        #expect(model.state == .loaded)
        #expect(model.chats == [chat])
    }

    @Test
    @MainActor
    func send_nonActiveChatTarget_rejectsSendAndKeepsMessages() async {
        let chatA = makeChat(id: "chat-a", title: "A", updatedAtUnixMs: 1)
        let chatB = makeChat(id: "chat-b", title: "B", updatedAtUnixMs: 2)
        let messageA = makeMessage(
            id: "a1", role: "user", content: "from A", timestampUnixS: 1)
        let bridge = GatedMessagesBridge(
            gatedChatId: "unrelated",
            chatA: chatA,
            chatB: chatB,
            messagesByChat: [chatA.id: [messageA]]
        )
        let model = ChatListModel(bridge: bridge)
        await model.load()
        await model.open(chatA)
        #expect(model.messageState == .loaded)
        #expect(model.messages == [messageA])

        // New chat view appeared before its `.task` called open(chatB):
        // activeChatId is still A and messageState is still `.loaded`, but a
        // send for B must be rejected without touching messages or draft.
        model.draft = "hello for B"
        model.send(chatId: chatB.id, modelId: model.activeModelId)
        #expect(!model.isStreaming)
        #expect(model.draft == "hello for B")
        #expect(model.messages == [messageA])
    }

    @Test
    @MainActor
    func cancelSend_midStream_stopsStreamingAndResetsDraft() async throws {
        let model = ChatListModel(bridge: MockDokkBridge())
        await model.load()
        let chat = try #require(model.chats.first)
        await model.open(chat)

        model.draft = "hello"
        model.send(chatId: chat.id, modelId: model.activeModelId)
        #expect(model.isStreaming)

        try? await Task.sleep(nanoseconds: 70_000_000)
        let contentAtCancel = model.messages.last?.content ?? ""
        #expect(!contentAtCancel.isEmpty)

        model.cancelSend()
        #expect(!model.isStreaming)
        #expect(model.draft == "")

        try? await Task.sleep(nanoseconds: 150_000_000)
        #expect(model.messages.last?.content == contentAtCancel)
    }
}

/// Consumes the first signal from a gate stream, failing the test on timeout
/// instead of hanging forever.
@MainActor
private func waitForGate(_ stream: AsyncStream<Void>) async {
    var iterator = stream.makeAsyncIterator()
    let signal: Void? = await iterator.next()
    #expect(signal != nil)
}
