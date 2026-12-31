import DokkCore
import DokkDesignSystem
import SwiftUI

public struct MessageListView: View {
    let chat: DokkChat
    private let model: ChatListModel
    @State private var loadAttempt = 0
    @State private var columnWidth = DokkTheme.Layout.Content.maxWidth

    public init(chat: DokkChat, model: ChatListModel) {
        self.chat = chat
        self.model = model
    }

    public var body: some View {
        @Bindable var model = model
        VStack(spacing: DokkTheme.Spacing.none) {
            ScrollView {
                historyContent
                    .frame(maxWidth: ChatFlowMetrics.contentWidth(column: columnWidth))
                    .frame(maxWidth: .infinity)
                    .padding(.horizontal, ChatFlowMetrics.transcriptPadX)
            }
            .background(DokkTheme.Palette.background)
            .onGeometryChange(for: CGFloat.self, of: { $0.size.width }) {
                columnWidth = $0
            }

            ChatComposerMolecule(
                draft: $model.draft,
                canCompose: model.messageState == .loaded,
                isStreaming: model.isStreaming,
                sendAction: {
                    model.send(chatId: chat.id, modelId: model.activeModelId)
                },
                stopAction: { model.cancelSend() }
            )
            .frame(maxWidth: ChatFlowMetrics.composerWidth(column: columnWidth))
            .frame(maxWidth: .infinity)
            .padding(.horizontal, DokkTheme.Layout.Composer.sideClearance)
            .padding(.bottom, DokkTheme.Layout.Composer.dockInset)
            .background(DokkTheme.Palette.background)
        }
        .navigationTitle(chat.title)
        .task(
            id: MessageLoadKey(chatId: chat.id, attempt: loadAttempt)
        ) {
            await model.open(chat)
        }
        .onDisappear { model.cancelSend() }
    }

    @ViewBuilder
    private var historyContent: some View {
        switch model.messageState {
        case .idle, .loading:
            VStack(alignment: .leading, spacing: DokkTheme.Spacing.sm) {
                DokkSkeleton(height: DokkTheme.Spacing.xl)
                DokkSkeleton(
                    width: DokkTheme.Layout.Content.maxWidth / 2,
                    height: DokkTheme.Spacing.xl
                )
                DokkSkeleton(height: DokkTheme.Spacing.xl)
            }
            .padding(.vertical, DokkTheme.Spacing.xl)
            .accessibilityLabel("Loading messages")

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
                LazyVStack(alignment: .leading, spacing: DokkTheme.Spacing.none) {
                    ForEach(Array(model.messages.enumerated()), id: \.element.id) {
                        index, message in
                        MessageBubbleView(message: message)
                            .padding(
                                .top,
                                index == 0 ? DokkTheme.Spacing.none : DokkTheme.Spacing.md
                            )
                    }
                }
                .padding(.vertical, DokkTheme.Spacing.lg)
            }
        }
    }
}

private struct MessageLoadKey: Hashable {
    let chatId: String
    let attempt: Int
}
