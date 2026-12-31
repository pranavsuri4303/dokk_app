import DokkCore
import DokkDesignSystem
import SwiftUI

/// Chat list with loading / error / loaded states. When a streaming
/// destination is injected, pushes it; otherwise falls back to MessageListView.
public struct ChatListView: View {
    private let model: ChatListModel
    private let streamingDestination: ((DokkChat) -> AnyView)?

    /// Init without streaming: falls back to MessageListView.
    public init(model: ChatListModel) {
        self.model = model
        self.streamingDestination = nil
    }

    /// Init with a streaming destination closure from the app composition root.
    public init(
        model: ChatListModel,
        streamingDestination: @escaping (DokkChat) -> some View
    ) {
        self.model = model
        self.streamingDestination = { AnyView(streamingDestination($0)) }
    }

    public var body: some View {
        List {
            switch model.state {
            case .idle, .loading:
                VStack(alignment: .leading, spacing: DokkTheme.Spacing.sm) {
                    ForEach(0..<4, id: \.self) { _ in
                        DokkSkeleton(height: DokkTheme.Density.RowHeight.comfortable)
                    }
                }
                .padding(.vertical, DokkTheme.Spacing.md)
                .accessibilityLabel("Loading chats")
                .listRowBackground(Color.clear)

            case .failed(let message):
                VStack(alignment: .leading, spacing: DokkTheme.Spacing.sm) {
                    Text("Could not load chats")
                        .font(.dokkHeadline)
                        .foregroundStyle(DokkTheme.Palette.text)
                    Text(message)
                        .font(.dokkBody)
                        .foregroundStyle(DokkTheme.Palette.textSecondary)
                    Button("Retry") { model.reload() }
                        .buttonStyle(.borderedProminent)
                        .tint(DokkTheme.Palette.accent)
                }
                .padding(.vertical, DokkTheme.Spacing.md)
                .listRowBackground(Color.clear)

            case .loaded:
                if model.chats.isEmpty {
                    VStack(spacing: DokkTheme.Spacing.xs) {
                        Text("No chats yet")
                            .font(.dokkHeadline)
                            .foregroundStyle(DokkTheme.Palette.text)
                        Text("Start a conversation and it will appear here.")
                            .font(.dokkBody)
                            .foregroundStyle(DokkTheme.Palette.textSecondary)
                    }
                    .frame(maxWidth: .infinity, alignment: .center)
                    .padding(.vertical, DokkTheme.Spacing.xl)
                    .listRowBackground(Color.clear)
                } else {
                    ForEach(model.chats) { chat in
                        NavigationLink(value: chat) {
                            VStack(
                                alignment: .leading,
                                spacing: DokkTheme.Spacing.xs
                            ) {
                                Text(chat.title)
                                    .font(.dokkBodyStrong)
                                    .foregroundStyle(DokkTheme.Palette.text)
                                Text(
                                    chatUpdatedAt(chat),
                                    format: .dateTime.month().day().hour()
                                        .minute()
                                )
                                .font(.dokkCaption)
                                .foregroundStyle(DokkTheme.Palette.textMuted)
                            }
                            .padding(.vertical, DokkTheme.Spacing.xs)
                        }
                        .listRowBackground(DokkTheme.Palette.surface)
                        .listRowSeparatorTint(DokkTheme.Palette.border)
                    }
                }
            }
        }
        .scrollContentBackground(.hidden)
        .background(DokkTheme.Palette.background)
        .navigationTitle("Chats")
        .task {
            if model.state != .loaded { await model.load() }
        }
        .onDisappear { model.cancelLoad() }
        .navigationDestination(for: DokkChat.self) { chat in
            if let dest = streamingDestination {
                dest(chat)
            } else {
                MessageListView(chat: chat, model: model)
            }
        }
    }

    private func chatUpdatedAt(_ chat: DokkChat) -> Date {
        Date(timeIntervalSince1970: TimeInterval(chat.updatedAtUnixMs) / 1000.0)
    }
}
