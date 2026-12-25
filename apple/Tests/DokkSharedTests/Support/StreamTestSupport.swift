import DokkCore
import Foundation

@testable import DokkShared

/// Scripted `StreamSource` that replays a pre-built event sequence on
/// `streamEvents` and returns fixed messages on `fetchMessages`. A non-zero
/// `delayNs` spaces events so tests can cancel mid-stream.
final class ScriptedStreamSource: ChatStreamModel.StreamSource, @unchecked Sendable {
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

func makeMsg(id: String, role: String, content: String, ts: Int64) -> DokkMessage {
    DokkMessage(id: id, role: role, content: content, timestampUnixS: ts, model: nil)
}

func deltaEvent(
    chatId: String = "c1", msgId: String = "m1", text: String,
    seq: Int64? = nil
) -> DokkCore.DokkStreamEvent {
    .delta(chatId: chatId, messageId: msgId, delta: text, sequence: seq)
}

func reasoningDeltaEvent(
    chatId: String = "c1", msgId: String = "m1", text: String,
    seq: Int64? = nil
) -> DokkCore.DokkStreamEvent {
    .reasoningDelta(chatId: chatId, messageId: msgId, delta: text, sequence: seq)
}

func toolItemEvent(
    chatId: String = "c1", msgId: String = "m1", json: String,
    completed: Bool
) -> DokkCore.DokkStreamEvent {
    .toolItem(chatId: chatId, messageId: msgId, itemJson: json, completed: completed)
}

func sourceEvent(
    chatId: String = "c1", msgId: String = "m1",
    json: String
) -> DokkCore.DokkStreamEvent {
    .source(chatId: chatId, messageId: msgId, sourceJson: json)
}

func statusEvent(
    chatId: String = "c1", msgId: String = "m1",
    json: String
) -> DokkCore.DokkStreamEvent {
    .status(chatId: chatId, messageId: msgId, statusJson: json)
}

func doneEvent(
    chatId: String = "c1", msgId: String = "m1",
    title: String? = nil,
    output: String = "[]",
    usage: String? = nil
) -> DokkCore.DokkStreamEvent {
    .done(
        chatId: chatId, messageId: msgId, title: title, outputJson: output,
        usageJson: usage)
}

func errorEvent(
    chatId: String = "c1", msgId: String = "m1",
    message: String
) -> DokkCore.DokkStreamEvent {
    .error(chatId: chatId, messageId: msgId, message: message)
}

func titleEvent(
    chatId: String = "c1",
    title: String
) -> DokkCore.DokkStreamEvent {
    .title(chatId: chatId, title: title)
}

/// Convenience: open a chat on a fresh model so `send()` has an `activeChatId`.
@MainActor
func makeOpenStreamModel(
    source: ScriptedStreamSource,
    chatId: String = "c1"
) async -> ChatStreamModel {
    let model = ChatStreamModel(streamSource: source)
    await model.open(chatId: chatId, title: "Test")
    return model
}

func messageFields(
    _ item: StreamItem
) -> (role: StreamItemRole, content: String, isComplete: Bool)? {
    guard case .message(_, let role, let content, let isComplete) = item else {
        return nil
    }
    return (role, content, isComplete)
}

/// Polls until the model leaves `.streaming` (bounded so a hung stream fails).
@MainActor
func waitForStreamToSettle(
    _ model: ChatStreamModel,
    timeoutNanoseconds: UInt64 = 5_000_000_000
) async {
    let step: UInt64 = 10_000_000
    var elapsed: UInt64 = 0
    while model.state == .streaming && elapsed < timeoutNanoseconds {
        try? await Task.sleep(nanoseconds: step)
        elapsed += step
    }
}
