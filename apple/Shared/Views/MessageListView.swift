import DokkCore
import SwiftUI

/// Conversation view: message bubbles plus a shared ChatComposerMolecule.
public struct MessageListView: View {
    let chat: DokkChat
    private let model: ChatListModel
    @State private var loadAttempt = 0

    public init(chat: DokkChat, model: ChatListModel) {
        self.chat = chat
        self.model = model
    }

    public var body: some View {
        @Bindable var model = model
        VStack(spacing: DokkTheme.Spacing.none) {
            ScrollView {
                switch model.messageState {
                case .idle, .loading:
                    ProgressView("Loading messages\u{2026}")
                        .controlSize(.regular)
                        .frame(maxWidth: .infinity, alignment: .center)
                        .padding(.vertical, DokkTheme.Spacing.xl)

                case .failed(let message):
                    VStack(alignment: .leading, spacing: DokkTheme.Spacing.sm) {
                        Text("Could not load messages")
                            .font(.dokkHeadline)
                            .foregroundStyle(DokkTheme.Palette.text)
                        Text(message)
                            .font(.dokkBody)
                            .foregroundStyle(DokkTheme.Palette.textSecondary)
                        Button("Retry") {
                            loadAttempt += 1
                        }
                        .buttonStyle(.borderedProminent)
                        .tint(DokkTheme.Palette.accent)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(DokkTheme.Spacing.lg)

                case .loaded:
                    if model.messages.isEmpty {
                        VStack(spacing: DokkTheme.Spacing.xs) {
                            Text("No messages yet")
                                .font(.dokkBodyStrong)
                                .foregroundStyle(DokkTheme.Palette.text)
                            Text("Send a message to start the conversation.")
                                .font(.dokkBody)
                                .foregroundStyle(DokkTheme.Palette.textSecondary)
                        }
                        .frame(maxWidth: .infinity, alignment: .center)
                        .padding(.vertical, DokkTheme.Spacing.xl)
                    } else {
                        LazyVStack(
                            alignment: .leading, spacing: DokkTheme.Spacing.lg
                        ) {
                            ForEach(model.messages) { message in
                                MessageBubbleView(message: message)
                            }
                        }
                        .padding(.vertical, DokkTheme.Spacing.lg)
                    }
                }
            }
            .background(DokkTheme.Palette.background)

            ChatComposerMolecule(
                draft: $model.draft,
                canCompose: model.messageState == .loaded,
                isStreaming: model.isStreaming,
                sendAction: {
                    model.send(chatId: chat.id, modelId: model.activeModelId)
                },
                stopAction: { model.cancelSend() }
            )
            .background(DokkTheme.Palette.surface)
            .overlay(alignment: .top) {
                Rectangle()
                    .fill(DokkTheme.Palette.border)
                    .frame(height: DokkTheme.BorderWidth.thin)
            }
        }
        .navigationTitle(chat.title)
        .task(
            id: MessageLoadKey(chatId: chat.id, attempt: loadAttempt)
        ) {
            await model.open(chat)
        }
        .onDisappear { model.cancelSend() }
    }
}

private struct MessageLoadKey: Hashable {
    let chatId: String
    let attempt: Int
}
