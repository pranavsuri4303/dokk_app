import DokkCore
import Foundation
import Testing

@testable import DokkShared

@Suite("ChatStreamModel", .tags(.unit))
struct ChatStreamModelTests {
    @Test
    @MainActor
    func init_freshModel_startsIdleWithEmptyState() {
        let model = ChatStreamModel(streamSource: ScriptedStreamSource())

        #expect(model.state == .idle)
        #expect(model.items.isEmpty)
        #expect(model.draft == "")
        #expect(model.activeChatId == nil)
    }

    @Test
    @MainActor
    func open_chatWithMessages_loadsReadyWithMessages() async throws {
        let messages = [
            makeMsg(id: "m1", role: "user", content: "Hello", ts: 1),
            makeMsg(id: "m2", role: "assistant", content: "Hi there", ts: 2),
        ]
        let model = await makeOpenStreamModel(
            source: ScriptedStreamSource(messages: messages))

        #expect(model.state == .ready)
        #expect(model.activeChatId == "c1")
        #expect(model.title == "Test")
        #expect(model.items.count == 2)
        let user = try #require(messageFields(model.items[0]))
        #expect(user.role == .user)
        #expect(user.content == "Hello")
        #expect(user.isComplete)
        let assistant = try #require(messageFields(model.items[1]))
        #expect(assistant.role == .assistant)
        #expect(assistant.content == "Hi there")
        #expect(assistant.isComplete)
    }

    @Test
    @MainActor
    func open_emptyChat_landsReadyWithNoItems() async {
        let model = await makeOpenStreamModel(
            source: ScriptedStreamSource(messages: []))

        #expect(model.state == .ready)
        #expect(model.items.isEmpty)
    }

    @Test(arguments: ["", "   ", "\n\t", "  \n "])
    @MainActor
    func send_emptyOrWhitespaceDraft_isRejected(draft: String) async {
        let model = await makeOpenStreamModel(
            source: ScriptedStreamSource(messages: []))

        model.draft = draft
        model.send(modelId: "test-model")

        #expect(model.state == .ready)
        #expect(model.items.isEmpty)
        #expect(model.draft == draft)
    }

    @Test
    @MainActor
    func send_whileStreaming_rejectsSecondSendAndPreservesDraft() async {
        let events: [DokkCore.DokkStreamEvent] = [
            deltaEvent(text: "Slow"),
            deltaEvent(text: " reply"),
            doneEvent(),
        ]
        let source = ScriptedStreamSource(events: events, delayNs: 100_000_000)
        let model = await makeOpenStreamModel(source: source)

        model.draft = "first"
        model.send(modelId: "test-model")

        // While streaming, another send must be rejected.
        model.draft = "second"
        model.send(modelId: "test-model")

        #expect(model.draft == "second")
        let userMessages = model.items.filter {
            if case .message(_, .user, _, _) = $0 { true } else { false }
        }
        #expect(userMessages.count == 1)
    }

    @Test
    @MainActor
    func cancelStream_midStream_stopsProcessingAndCompletesMessage() async throws {
        let events: [DokkCore.DokkStreamEvent] = [
            deltaEvent(text: "Slow"),
            deltaEvent(text: " reply"),
            deltaEvent(text: " that"),
            deltaEvent(text: " takes"),
            deltaEvent(text: " time"),
            doneEvent(),
        ]
        let source = ScriptedStreamSource(events: events, delayNs: 200_000_000)
        let model = await makeOpenStreamModel(source: source)

        model.draft = "test"
        model.send(modelId: "test-model")
        #expect(model.state == .streaming)

        // Let a couple events arrive, then cancel.
        try? await Task.sleep(nanoseconds: 250_000_000)
        model.cancelStream()

        #expect(model.state == .ready)
        let assistantItems = model.items.filter {
            if case .message(_, .assistant, _, _) = $0 { true } else { false }
        }
        let last = try #require(assistantItems.last.flatMap(messageFields))
        #expect(last.isComplete)
    }

    @Test
    @MainActor
    func cancelStream_doubleCancel_isIdempotent() async {
        let model = await makeOpenStreamModel(source: ScriptedStreamSource())

        model.draft = "test"
        model.send(modelId: "test-model")

        model.cancelStream()
        model.cancelStream()
        #expect(model.state == .ready)
    }

    @Test
    @MainActor
    func startNewChat_previousStateCleared_addsUserAndPlaceholder() async {
        let messages = [makeMsg(id: "m1", role: "user", content: "old", ts: 1)]
        let model = ChatStreamModel(
            streamSource: ScriptedStreamSource(messages: messages))

        await model.open(chatId: "old-cid", title: "Old chat")
        #expect(model.items.count == 1)

        model.draft = "new message"
        model.startNewChat(modelId: "test-model")
        #expect(model.activeChatId == nil)
        #expect(model.title == "")
        // Items are cleared then repopulated with the user message + placeholder.
        #expect(model.items.count == 2)
    }
}
