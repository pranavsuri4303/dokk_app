import DokkCore
import Foundation
import XCTest

@testable import DokkShared

// MARK: - Scripted fake stream source

/// Scripted `StreamSource` that replays a pre-built event sequence on
/// `streamEvents` and returns fixed messages on `fetchMessages`. The
/// stream is driven by a continuation the test can yield into, enabling
/// deterministic interleaving with view-model operations.
private final class ScriptedStreamSource: ChatStreamModel.StreamSource, @unchecked Sendable {
    let messages: [DokkMessage]
    private let events: [DokkCore.DokkStreamEvent]
    private let delayNs: UInt64

    init(
        messages: [DokkMessage] = [],
        events: [DokkCore.DokkStreamEvent] = [],
        delayNs: UInt64 = 0
    ) {
        self.messages = messages
        self.events = events
        self.delayNs = delayNs
    }

    func fetchMessages(chatId _: String) async -> [DokkMessage] { messages }

    func streamEvents(chatId _: String) -> AsyncStream<DokkCore.DokkStreamEvent> {
        let events = self.events
        let delayNs = self.delayNs
        return AsyncStream { continuation in
            let task = Task {
                for event in events {
                    guard !Task.isCancelled else {
                        continuation.finish()
                        return
                    }
                    if delayNs > 0 {
                        try? await Task.sleep(nanoseconds: delayNs)
                    }
                    continuation.yield(event)
                }
                continuation.finish()
            }
            continuation.onTermination = { _ in task.cancel() }
        }
    }
}

// MARK: - Helpers

private func makeMsg(id: String, role: String, content: String, ts: Int64) -> DokkMessage {
    DokkMessage(id: id, role: role, content: content, timestampUnixS: ts, model: nil)
}

private func deltaEvent(
    chatId: String = "c1", msgId: String = "m1", text: String,
    seq: Int64? = nil
) -> DokkCore.DokkStreamEvent {
    .delta(chatId: chatId, messageId: msgId, delta: text, sequence: seq)
}

private func reasoningDeltaEvent(
    chatId: String = "c1", msgId: String = "m1", text: String,
    seq: Int64? = nil
) -> DokkCore.DokkStreamEvent {
    .reasoningDelta(chatId: chatId, messageId: msgId, delta: text, sequence: seq)
}

private func toolItemEvent(
    chatId: String = "c1", msgId: String = "m1", json: String,
    completed: Bool
) -> DokkCore.DokkStreamEvent {
    .toolItem(chatId: chatId, messageId: msgId, itemJson: json, completed: completed)
}

private func sourceEvent(
    chatId: String = "c1", msgId: String = "m1",
    json: String
) -> DokkCore.DokkStreamEvent {
    .source(chatId: chatId, messageId: msgId, sourceJson: json)
}

private func statusEvent(
    chatId: String = "c1", msgId: String = "m1",
    json: String
) -> DokkCore.DokkStreamEvent {
    .status(chatId: chatId, messageId: msgId, statusJson: json)
}

private func doneEvent(
    chatId: String = "c1", msgId: String = "m1",
    title: String? = nil,
    output: String = "[]",
    usage: String? = nil
) -> DokkCore.DokkStreamEvent {
    .done(
        chatId: chatId, messageId: msgId, title: title, outputJson: output,
        usageJson: usage)
}

private func errorEvent(
    chatId: String = "c1", msgId: String = "m1",
    message: String
) -> DokkCore.DokkStreamEvent {
    .error(chatId: chatId, messageId: msgId, message: message)
}

private func titleEvent(
    chatId: String = "c1",
    title: String
) -> DokkCore.DokkStreamEvent {
    .title(chatId: chatId, title: title)
}

// MARK: - Helpers (model setup)

/// Convenience: open a chat on the model so `send()` has an `activeChatId`.
@MainActor
private func setUpOpenModel(
    source: ScriptedStreamSource,
    chatId: String = "c1"
) async -> ChatStreamModel {
    let model = ChatStreamModel(streamSource: source)
    await model.open(chatId: chatId, title: "Test")
    return model
}

// MARK: - Tests

final class ChatStreamModelTests: XCTestCase {

    // MARK: Initial state

    @MainActor
    func testInitialStateIsIdle() {
        let source = ScriptedStreamSource()
        let model = ChatStreamModel(streamSource: source)
        XCTAssertEqual(model.state, .idle)
        XCTAssertTrue(model.items.isEmpty)
        XCTAssertEqual(model.draft, "")
        XCTAssertNil(model.activeChatId)
    }

    // MARK: Open chat

    @MainActor
    func testOpenLoadsMessages() async {
        let messages = [
            makeMsg(id: "m1", role: "user", content: "Hello", ts: 1),
            makeMsg(id: "m2", role: "assistant", content: "Hi there", ts: 2),
        ]
        let source = ScriptedStreamSource(messages: messages)
        let model = ChatStreamModel(streamSource: source)

        await model.open(chatId: "c1", title: "Test chat")

        XCTAssertEqual(model.state, .ready)
        XCTAssertEqual(model.activeChatId, "c1")
        XCTAssertEqual(model.title, "Test chat")
        XCTAssertEqual(model.items.count, 2)
        if case .message(_, let role, let content, let complete) = model.items[0] {
            XCTAssertEqual(role, .user)
            XCTAssertEqual(content, "Hello")
            XCTAssertTrue(complete)
        } else {
            XCTFail("Expected user message")
        }
        if case .message(_, let role, let content, let complete) = model.items[1] {
            XCTAssertEqual(role, .assistant)
            XCTAssertEqual(content, "Hi there")
            XCTAssertTrue(complete)
        } else {
            XCTFail("Expected assistant message")
        }
    }

    @MainActor
    func testOpenEmptyChatShowsReadyState() async {
        let source = ScriptedStreamSource(messages: [])
        let model = ChatStreamModel(streamSource: source)

        await model.open(chatId: "c1", title: "Empty")

        XCTAssertEqual(model.state, .ready)
        XCTAssertTrue(model.items.isEmpty)
    }

    // MARK: Streaming — delta events

    @MainActor
    func testDeltaEventsAccumulateIntoAssistantMessage() async {
        let events: [DokkCore.DokkStreamEvent] = [
            deltaEvent(text: "Hello"),
            deltaEvent(text: " "),
            deltaEvent(text: "world"),
            doneEvent(),
        ]
        let source = ScriptedStreamSource(events: events)
        let model = await setUpOpenModel(source: source)

        model.draft = "Hi"
        model.send(modelId: "test-model")

        // Should have user + assistant placeholder
        XCTAssertEqual(model.state, .streaming)
        // Stream runs in a task; wait for completion.
        let expectation = expectation(description: "stream completes")
        Task {
            // Poll until streaming finishes.
            while model.state == .streaming {
                try? await Task.sleep(nanoseconds: 10_000_000)
            }
            expectation.fulfill()
        }
        await fulfillment(of: [expectation], timeout: 5.0)

        XCTAssertEqual(model.state, .ready)
        // Items: user message (Hi), assistant message (Hello world)
        XCTAssertEqual(model.items.count, 2)
        if case .message(_, let role, let content, let complete) = model.items[1] {
            XCTAssertEqual(role, .assistant)
            XCTAssertEqual(content, "Hello world")
            XCTAssertTrue(complete)
        } else {
            XCTFail("Expected assistant message with accumulated deltas")
        }
    }

    // MARK: Streaming — tool events

    @MainActor
    func testToolItemAppearsInStream() async {
        let toolJson = #"{"type":"function_call","function":{"name":"web.search"}}"#
        let events: [DokkCore.DokkStreamEvent] = [
            deltaEvent(text: "Let me search"),
            toolItemEvent(json: toolJson, completed: false),
            toolItemEvent(json: toolJson, completed: true),
            doneEvent(),
        ]
        let source = ScriptedStreamSource(events: events)
        let model = await setUpOpenModel(source: source)

        model.draft = "search for it"
        model.send(modelId: "test-model")

        let expectation = expectation(description: "stream completes")
        Task {
            while model.state == .streaming {
                try? await Task.sleep(nanoseconds: 10_000_000)
            }
            expectation.fulfill()
        }
        await fulfillment(of: [expectation], timeout: 5.0)

        // Items: user + assistant + tool (added, false) + tool (added, true)
        XCTAssertGreaterThanOrEqual(model.items.count, 4)
        let toolItems = model.items.filter {
            if case .tool = $0 { true } else { false }
        }
        XCTAssertEqual(toolItems.count, 2)
    }

    // MARK: Streaming — citation events

    @MainActor
    func testCitationAppearsInStream() async {
        let citeJson =
            #"{"source":{"name":"Dokk docs","url":"https://dokk.dev"},"document":["Dokk docs"],"metadata":[{"source":"https://dokk.dev","name":"Dokk docs"}]}"#
        let events: [DokkCore.DokkStreamEvent] = [
            deltaEvent(text: "Citations:"),
            sourceEvent(json: citeJson),
            doneEvent(),
        ]
        let source = ScriptedStreamSource(events: events)
        let model = await setUpOpenModel(source: source)

        model.draft = "cite something"
        model.send(modelId: "test-model")

        let expectation = expectation(description: "stream completes")
        Task {
            while model.state == .streaming {
                try? await Task.sleep(nanoseconds: 10_000_000)
            }
            expectation.fulfill()
        }
        await fulfillment(of: [expectation], timeout: 5.0)

        let citations = model.items.filter {
            if case .citation = $0 { true } else { false }
        }
        XCTAssertEqual(citations.count, 1)
        if case .citation(_, _, let title, let url) = citations[0] {
            XCTAssertEqual(title, "Dokk docs")
            XCTAssertEqual(url, "https://dokk.dev")
        } else {
            XCTFail("Expected citation")
        }
    }

    // MARK: Streaming — status events

    @MainActor
    func testStatusAppearsInStream() async {
        let statusJson = #"{"description":"Searching knowledge base"}"#
        let events: [DokkCore.DokkStreamEvent] = [
            statusEvent(json: statusJson),
            deltaEvent(text: "Found something"),
            doneEvent(),
        ]
        let source = ScriptedStreamSource(events: events)
        let model = await setUpOpenModel(source: source)

        model.draft = "test"
        model.send(modelId: "test-model")

        let expectation = expectation(description: "stream completes")
        Task {
            while model.state == .streaming {
                try? await Task.sleep(nanoseconds: 10_000_000)
            }
            expectation.fulfill()
        }
        await fulfillment(of: [expectation], timeout: 5.0)

        let statuses = model.items.filter {
            if case .status = $0 { true } else { false }
        }
        XCTAssertEqual(statuses.count, 1)
    }

    // MARK: Streaming — error events

    @MainActor
    func testErrorEventSetsErrorState() async {
        let events: [DokkCore.DokkStreamEvent] = [
            deltaEvent(text: "Part"),
            errorEvent(message: "Connection lost"),
        ]
        let source = ScriptedStreamSource(events: events)
        let model = await setUpOpenModel(source: source)

        model.draft = "test"
        model.send(modelId: "test-model")

        let expectation = expectation(description: "stream fails")
        Task {
            while model.state == .streaming {
                try? await Task.sleep(nanoseconds: 10_000_000)
            }
            expectation.fulfill()
        }
        await fulfillment(of: [expectation], timeout: 5.0)

        if case .error(let msg) = model.state {
            XCTAssertEqual(msg, "Connection lost")
        } else {
            XCTFail("Expected error state, got \(model.state)")
        }

        // Assistant message should be marked complete.
        let assistantItems = model.items.filter {
            if case .message(_, .assistant, _, _) = $0 { true } else { false }
        }
        if let last = assistantItems.last,
            case .message(_, _, _, let complete) = last
        {
            XCTAssertTrue(complete)
        }

        // Error item should be in the stream.
        let errors = model.items.filter {
            if case .streamError = $0 { true } else { false }
        }
        XCTAssertEqual(errors.count, 1)
    }

    // MARK: Cancellation

    @MainActor
    func testCancelStreamStopsProcessing() async {
        let events: [DokkCore.DokkStreamEvent] = [
            deltaEvent(text: "Slow"),
            deltaEvent(text: " reply"),
            deltaEvent(text: " that"),
            deltaEvent(text: " takes"),
            deltaEvent(text: " time"),
            doneEvent(),
        ]
        // Simulate slow stream so we can cancel mid-way.
        let source = ScriptedStreamSource(events: events, delayNs: 200_000_000)
        let model = await setUpOpenModel(source: source)

        model.draft = "test"
        model.send(modelId: "test-model")
        XCTAssertEqual(model.state, .streaming)

        // Let a couple events arrive, then cancel.
        try? await Task.sleep(nanoseconds: 250_000_000)
        model.cancelStream()

        XCTAssertEqual(model.state, .ready)
        // Assistant message should be marked complete after cancel.
        let assistantItems = model.items.filter {
            if case .message(_, .assistant, _, _) = $0 { true } else { false }
        }
        if let last = assistantItems.last,
            case .message(_, _, _, let complete) = last
        {
            XCTAssertTrue(complete)
        }
    }

    @MainActor
    func testCancelStreamIsIdempotent() async {
        let source = ScriptedStreamSource()
        let model = await setUpOpenModel(source: source)

        model.draft = "test"
        model.send(modelId: "test-model")

        model.cancelStream()
        model.cancelStream()
        // Double cancel should be harmless.
        XCTAssertEqual(model.state, .ready)
    }

    // MARK: Title update

    @MainActor
    func testTitleEventUpdatesTitle() async {
        let events: [DokkCore.DokkStreamEvent] = [
            deltaEvent(text: "hey"),
            titleEvent(title: "Server-assigned title"),
            doneEvent(),
        ]
        let source = ScriptedStreamSource(events: events)
        let model = await setUpOpenModel(source: source)

        model.draft = "test"
        model.send(modelId: "test-model")

        let expectation = expectation(description: "stream completes")
        Task {
            while model.state == .streaming {
                try? await Task.sleep(nanoseconds: 10_000_000)
            }
            expectation.fulfill()
        }
        await fulfillment(of: [expectation], timeout: 5.0)

        XCTAssertEqual(model.title, "Server-assigned title")
    }

    @MainActor
    func testDoneAdoptsServerAssignedChatId() async {
        let events: [DokkCore.DokkStreamEvent] = [
            deltaEvent(chatId: "server-cid", text: "yo"),
            doneEvent(chatId: "server-cid"),
        ]
        let source = ScriptedStreamSource(events: events)
        let model = ChatStreamModel(streamSource: source)
        model.draft = "new chat"
        model.startNewChat(modelId: "test-model")

        let expectation = expectation(description: "stream completes")
        Task {
            while model.state == .streaming {
                try? await Task.sleep(nanoseconds: 10_000_000)
            }
            expectation.fulfill()
        }
        await fulfillment(of: [expectation], timeout: 5.0)

        XCTAssertEqual(model.activeChatId, "server-cid")
    }

    // MARK: Reasoning delta

    @MainActor
    func testReasoningDeltaPrependsMarker() async {
        let events: [DokkCore.DokkStreamEvent] = [
            reasoningDeltaEvent(text: "Let me think"),
            reasoningDeltaEvent(text: " about this"),
            deltaEvent(text: "Answer"),
            doneEvent(),
        ]
        let source = ScriptedStreamSource(events: events)
        let model = await setUpOpenModel(source: source)

        model.draft = "complex question"
        model.send(modelId: "test-model")

        let expectation = expectation(description: "stream completes")
        Task {
            while model.state == .streaming {
                try? await Task.sleep(nanoseconds: 10_000_000)
            }
            expectation.fulfill()
        }
        await fulfillment(of: [expectation], timeout: 5.0)

        if case .message(_, .assistant, let content, true) = model.items[1] {
            XCTAssertTrue(content.contains("[thinking]"))
            XCTAssertTrue(content.contains("Let me think"))
            XCTAssertTrue(content.contains("Answer"))
        } else {
            XCTFail("Expected assistant message with reasoning")
        }
    }

    // MARK: Send guard

    @MainActor
    func testSendDuringStreamingIsRejected() async {
        let events: [DokkCore.DokkStreamEvent] = [
            deltaEvent(text: "Slow"),
            deltaEvent(text: " reply"),
            doneEvent(),
        ]
        let source = ScriptedStreamSource(events: events, delayNs: 100_000_000)
        let model = await setUpOpenModel(source: source)

        model.draft = "first"
        model.send(modelId: "test-model")

        // While streaming, another send must be rejected.
        model.draft = "second"
        model.send(modelId: "test-model")

        // Draft should be preserved, not cleared.
        XCTAssertEqual(model.draft, "second")

        // Only one user message was appended (the first).
        let userMessages = model.items.filter {
            if case .message(_, .user, _, _) = $0 { true } else { false }
        }
        XCTAssertEqual(userMessages.count, 1)
    }

    @MainActor
    func testSendWithEmptyDraftIsRejected() async {
        let source = ScriptedStreamSource()
        let model = await setUpOpenModel(source: source)

        model.draft = "   "
        model.send(modelId: "test-model")

        // Model was opened (ready), send rejected because draft is empty.
        XCTAssertEqual(model.state, .ready)
    }

    @MainActor
    func testStartNewChatClearsPreviousState() async {
        // Simulate opening a chat, then starting a new one.
        let messages = [
            makeMsg(id: "m1", role: "user", content: "old", ts: 1)
        ]
        let source = ScriptedStreamSource(messages: messages)
        let model = ChatStreamModel(streamSource: source)

        await model.open(chatId: "old-cid", title: "Old chat")
        XCTAssertEqual(model.items.count, 1)

        model.draft = "new message"
        model.startNewChat(modelId: "test-model")
        XCTAssertNil(model.activeChatId)
        XCTAssertEqual(model.title, "")
        // Items are cleared then repopulated with the new user message.
        XCTAssertEqual(model.items.count, 2)  // user + assistant placeholder
    }
}
