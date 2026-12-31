import DokkCore
import Foundation
import Testing

@testable import DokkShared

@Suite("ChatStreamModel streaming", .tags(.unit))
struct ChatStreamModelStreamingTests {
    @Test
    @MainActor
    func stream_deltaEvents_accumulateIntoAssistantMessage() async throws {
        let events: [DokkCore.DokkStreamEvent] = [
            deltaEvent(text: "Hello"),
            deltaEvent(text: " "),
            deltaEvent(text: "world"),
            doneEvent(),
        ]
        let model = await makeOpenStreamModel(
            source: ScriptedStreamSource(events: events))

        model.draft = "Hi"
        model.send(modelId: "test-model")
        #expect(model.state == .streaming)
        await waitForStreamToSettle(model)

        #expect(model.state == .ready)
        #expect(model.items.count == 2)
        let assistant = try #require(messageFields(model.items[1]))
        #expect(assistant.role == .assistant)
        #expect(assistant.content == "Hello world")
        #expect(assistant.isComplete)
    }

    @Test
    @MainActor
    func stream_toolItemEvents_renderDistinctItems() async {
        let toolJson = #"{"type":"function_call","function":{"name":"web.search"}}"#
        let events: [DokkCore.DokkStreamEvent] = [
            deltaEvent(text: "Let me search"),
            toolItemEvent(json: toolJson, completed: false),
            toolItemEvent(json: toolJson, completed: true),
            doneEvent(),
        ]
        let model = await makeOpenStreamModel(
            source: ScriptedStreamSource(events: events))

        model.draft = "search for it"
        model.send(modelId: "test-model")
        await waitForStreamToSettle(model)

        // Items: user + assistant + tool (running) + tool (completed).
        #expect(model.items.count >= 4)
        let toolItems = model.items.filter {
            if case .tool = $0 { true } else { false }
        }
        #expect(toolItems.count == 2)
    }

    @Test
    @MainActor
    func stream_citationEvent_rendersCitationWithServerTitleAndURL() async throws {
        let citeJson =
            #"{"source":{"name":"Dokk docs","url":"https://dokk.dev"},"document":["Dokk docs"],"metadata":[{"source":"https://dokk.dev","name":"Dokk docs"}]}"#
        let events: [DokkCore.DokkStreamEvent] = [
            deltaEvent(text: "Citations:"),
            sourceEvent(json: citeJson),
            doneEvent(),
        ]
        let model = await makeOpenStreamModel(
            source: ScriptedStreamSource(events: events))

        model.draft = "cite something"
        model.send(modelId: "test-model")
        await waitForStreamToSettle(model)

        let citations = model.items.filter {
            if case .citation = $0 { true } else { false }
        }
        #expect(citations.count == 1)
        let citation = try #require(citations.first)
        guard case .citation(_, _, let title, let url) = citation else {
            Issue.record("Expected citation item")
            return
        }
        #expect(title == "Dokk docs")
        #expect(url == "https://dokk.dev")
    }

    @Test
    @MainActor
    func stream_statusEvent_rendersStatus() async {
        let statusJson = #"{"description":"Searching knowledge base"}"#
        let events: [DokkCore.DokkStreamEvent] = [
            statusEvent(json: statusJson),
            deltaEvent(text: "Found something"),
            doneEvent(),
        ]
        let model = await makeOpenStreamModel(
            source: ScriptedStreamSource(events: events))

        model.draft = "test"
        model.send(modelId: "test-model")
        await waitForStreamToSettle(model)

        let statuses = model.items.filter {
            if case .status = $0 { true } else { false }
        }
        #expect(statuses.count == 1)
    }

    @Test
    @MainActor
    func stream_errorEvent_setsErrorStateAndCompletesMessage() async throws {
        let events: [DokkCore.DokkStreamEvent] = [
            deltaEvent(text: "Part"),
            errorEvent(message: "Connection lost"),
        ]
        let model = await makeOpenStreamModel(
            source: ScriptedStreamSource(events: events))

        model.draft = "test"
        model.send(modelId: "test-model")
        await waitForStreamToSettle(model)

        #expect(model.state == .error("Connection lost"))

        let assistantItems = model.items.filter {
            if case .message(_, .assistant, _, _) = $0 { true } else { false }
        }
        let last = try #require(assistantItems.last.flatMap(messageFields))
        #expect(last.isComplete)

        let errors = model.items.filter {
            if case .streamError = $0 { true } else { false }
        }
        #expect(errors.count == 1)
    }

    @Test
    @MainActor
    func stream_titleEvent_updatesTitle() async {
        let events: [DokkCore.DokkStreamEvent] = [
            deltaEvent(text: "hey"),
            titleEvent(title: "Server-assigned title"),
            doneEvent(),
        ]
        let model = await makeOpenStreamModel(
            source: ScriptedStreamSource(events: events))

        model.draft = "test"
        model.send(modelId: "test-model")
        await waitForStreamToSettle(model)

        #expect(model.title == "Server-assigned title")
    }

    @Test
    @MainActor
    func stream_doneEventOnNewChat_adoptsServerAssignedChatId() async {
        let events: [DokkCore.DokkStreamEvent] = [
            deltaEvent(chatId: "server-cid", text: "yo"),
            doneEvent(chatId: "server-cid"),
        ]
        let model = ChatStreamModel(
            streamSource: ScriptedStreamSource(events: events))
        model.draft = "new chat"
        model.startNewChat(modelId: "test-model")

        await waitForStreamToSettle(model)

        #expect(model.activeChatId == "server-cid")
    }

    @Test
    @MainActor
    func stream_reasoningDelta_storesReasoningSeparatelyFromContent() async throws {
        let events: [DokkCore.DokkStreamEvent] = [
            reasoningDeltaEvent(text: "Let me think"),
            reasoningDeltaEvent(text: " about this"),
            deltaEvent(text: "Answer"),
            doneEvent(),
        ]
        let model = await makeOpenStreamModel(
            source: ScriptedStreamSource(events: events))

        model.draft = "complex question"
        model.send(modelId: "test-model")
        await waitForStreamToSettle(model)

        let assistantItem = model.items[1]
        let assistant = try #require(messageFields(assistantItem))
        #expect(assistant.content == "Answer")
        #expect(assistant.isComplete)

        guard case .message(let assistantId, .assistant, _, _) = assistantItem
        else {
            Issue.record("Expected assistant message")
            return
        }
        #expect(
            model.reasoningByAssistantId[assistantId] == "Let me think about this")
        #expect(model.reasoning(for: assistantId) == "Let me think about this")
    }
}
