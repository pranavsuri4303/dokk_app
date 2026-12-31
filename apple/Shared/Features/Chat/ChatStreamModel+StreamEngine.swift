import DokkCore
import DokkDesignSystem
import Foundation

extension ChatStreamModel {
    /// Fire the completion (REST) when a real controller is available.
    /// When testing with a scripted StreamSource, skip the REST call and
    /// stream directly from pre-built events.
    func runStream(
        chatId: String, modelId: String, content: String,
        assistantId: String, token: UUID
    ) async {
        defer { cleanup(token: token) }

        if let c = controller {
            do {
                _ = try await c.sendMessage(
                    chatId: chatId, modelId: modelId, content: content)
            } catch {
                handleError(
                    assistantId: assistantId, token: token,
                    message: error.localizedDescription)
                return
            }
        }

        let eventStream = streamSource.streamEvents(chatId: chatId)
        guard !Task.isCancelled, streamToken == token,
            activeChatId == chatId
        else { return }

        for await event in eventStream {
            guard !Task.isCancelled, streamToken == token else { break }
            guard activeChatId == nil || activeChatId == chatId else { break }
            apply(
                event: event, assistantId: assistantId, chatId: chatId,
                token: token)
        }
    }

    /// Vendor-native new-chat path: sendNewMessage kicks off the server
    /// agent loop. When testing with a scripted StreamSource, skip the
    /// REST call and stream directly from pre-built events.
    func runNewChatStream(
        modelId: String, content: String, assistantId: String, token: UUID
    ) async {
        defer { cleanup(token: token) }

        if let c = controller {
            do {
                _ = try await c.sendNewMessage(
                    modelId: modelId, content: content)
            } catch {
                handleError(
                    assistantId: assistantId, token: token,
                    message: error.localizedDescription)
                return
            }
        }

        // For new chats, activeChatId is nil — use a placeholder for the
        // subscription. The server-assigned chatId arrives in the first
        // event and is adopted in applyDone/applyDelta. The scripted test
        // source ignores the argument.
        let subChatId = activeChatId ?? "new-chat-placeholder"
        let eventStream = streamSource.streamEvents(chatId: subChatId)
        guard !Task.isCancelled, streamToken == token else { return }

        for await event in eventStream {
            guard !Task.isCancelled, streamToken == token else { break }
            guard activeChatId == nil || activeChatId == subChatId else { break }
            apply(
                event: event, assistantId: assistantId, chatId: subChatId,
                token: token)
        }
    }

    func handleError(
        assistantId: String, token: UUID, message: String
    ) {
        guard streamToken == token else { return }
        applyError(
            assistantId: assistantId, messageId: assistantId, message: message)
    }

    func cleanup(token: UUID) {
        guard streamToken == token else { return }
        streamTask = nil
        streamToken = nil
        if state == .streaming { state = .ready }
    }
}
