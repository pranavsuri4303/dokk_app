import DokkCore
import SwiftUI

/// Chat list with loading / error / loaded states. Designed to be embedded in
/// a NavigationStack provided by the platform root view. When a streaming
/// controller is available, pushes `ChatStreamView` for the selected chat;
/// otherwise falls back to the protocol-based `MessageListView`.
public struct ChatListView: View {
    private let model: ChatListModel
    private let streamingController: DokkController?

    /// `streamingController` is type-erased to `AnyObject?` so callers in
    /// app targets (which cannot directly import `DokkCore`) can pass the
    /// bridge's `liveController` without a module dependency.
    public init(model: ChatListModel, streamingController: AnyObject? = nil) {
        self.model = model
        self.streamingController = streamingController as? DokkController
    }

    public var body: some View {
        List {
            switch model.state {
            case .idle, .loading:
                ProgressView("Loading chats…")
                    .controlSize(.regular)
                    .frame(maxWidth: .infinity, alignment: .center)
                    .padding(.vertical, DokkTheme.Spacing.xl)
                    .listRowBackground(Color.clear)

            case .failed(let message):
                VStack(alignment: .leading, spacing: DokkTheme.Spacing.sm) {
                    Text("Could not load chats")
                        .font(.dokkHeadline)
                        .foregroundStyle(DokkTheme.Palette.text)
                    Text(message)
                        .font(.dokkBody)
                        .foregroundStyle(DokkTheme.Palette.textSecondary)
                    Button("Retry") {
                        model.reload()
                    }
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
                            VStack(alignment: .leading, spacing: DokkTheme.Spacing.xs) {
                                Text(chat.title)
                                    .font(.dokkBodyStrong)
                                    .foregroundStyle(DokkTheme.Palette.text)
                                Text(chatUpdatedAt(chat), format: .dateTime.month().day().hour().minute())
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
            if let controller = streamingController {
                StreamingChatView(
                    controller: controller,
                    activeModelId: model.activeModelId,
                    models: model.models,
                    chat: chat)
            } else {
                MessageListView(chat: chat, model: model)
            }
        }
    }

    /// Convert the generated Int64 millisecond timestamp to Date for display.
    private func chatUpdatedAt(_ chat: DokkChat) -> Date {
        Date(timeIntervalSince1970: TimeInterval(chat.updatedAtUnixMs) / 1000.0)
    }
}

private struct MessageLoadKey: Hashable {
    let chatId: String
    let attempt: Int
}

/// Conversation view: message bubbles plus a minimal composer.
struct MessageListView: View {
    let chat: DokkChat
    private let model: ChatListModel
    @State private var loadAttempt = 0

    init(chat: DokkChat, model: ChatListModel) {
        self.chat = chat
        self.model = model
    }

    var body: some View {
        @Bindable var model = model
        VStack(spacing: 0) {
            ScrollView {
                switch model.messageState {
                case .idle, .loading:
                    ProgressView("Loading messages…")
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
                        LazyVStack(alignment: .leading, spacing: DokkTheme.Spacing.lg) {
                            ForEach(model.messages) { message in
                                MessageBubbleView(message: message)
                            }
                        }
                        .padding(.vertical, DokkTheme.Spacing.lg)
                    }
                }
            }
            .background(DokkTheme.Palette.background)

            ComposerView(chat: chat, model: model)
                .background(DokkTheme.Palette.surface)
                .overlay(alignment: .top) {
                    Rectangle()
                        .fill(DokkTheme.Palette.border)
                        // TODO(tokens): request borderWidth token
                        .frame(height: 1)
                }
        }
        .navigationTitle(chat.title)
        .task(id: MessageLoadKey(chatId: chat.id, attempt: loadAttempt)) {
            await model.open(chat)
        }
        .onDisappear { model.cancelSend() }
    }
}

/// Composer bar extracted into its own View to satisfy `@Bindable` scope rules.
/// `@Bindable` only works inside a View's `body`, not in computed properties.
private struct ComposerView: View {
    let chat: DokkChat
    @Bindable var model: ChatListModel

    var body: some View {
        let canCompose = model.messageState == .loaded
        HStack(spacing: DokkTheme.Spacing.sm) {
            TextField("Message Dokk…", text: $model.draft, axis: .vertical)
                .textFieldStyle(.plain)
                .font(.dokkBody)
                .foregroundStyle(DokkTheme.Palette.text)
                .lineLimit(1...4)
                .padding(DokkTheme.Spacing.md)
                .background(DokkTheme.Palette.codeBackground)
                .clipShape(RoundedRectangle(cornerRadius: DokkTheme.Radius.md, style: .continuous))
                .overlay(
                    RoundedRectangle(cornerRadius: DokkTheme.Radius.md, style: .continuous)
                        // TODO(tokens): request borderWidth token
                        .strokeBorder(DokkTheme.Palette.border, lineWidth: 1)
                )
                .disabled(!canCompose)

            if model.isStreaming {
                Button {
                    model.cancelSend()
                } label: {
                    Image(systemName: "stop.circle.fill")
                        .font(.dokkTitle)
                }
                .buttonStyle(.plain)
                .foregroundStyle(DokkTheme.Palette.accent)
                .accessibilityLabel("Stop")
            } else {
                Button {
                    model.send(chatId: chat.id, modelId: model.activeModelId)
                } label: {
                    Image(systemName: "arrow.up.circle.fill")
                        .font(.dokkTitle)
                }
                .buttonStyle(.plain)
                .foregroundStyle(DokkTheme.Palette.accent)
                .disabled(!canCompose || model.draft.trimmingCharacters(in: .whitespaces).isEmpty)
                .accessibilityLabel("Send")
            }
        }
        .padding(DokkTheme.Spacing.md)
    }
}

/// Thin wrapper that creates and hosts a ChatStreamModel + ChatStreamView for
/// a single chat. Extracted to avoid non-View statements in ViewBuilder closures.
private struct StreamingChatView: View {
    @State private var streamModel: ChatStreamModel
    let models: [DokkModel]
    let chat: DokkChat

    init(controller: DokkController, activeModelId: String, models: [DokkModel], chat: DokkChat) {
        let model = ChatStreamModel(controller: controller)
        model.activeModelId = activeModelId
        _streamModel = State(wrappedValue: model)
        self.models = models
        self.chat = chat
    }

    var body: some View {
        ChatStreamView(model: streamModel, availableModels: models)
            .task {
                await streamModel.open(chatId: chat.id, title: chat.title)
            }
    }
}
