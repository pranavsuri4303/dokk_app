import DokkCore
import SwiftUI

/// Streaming conversation view with native event rendering. Each event type
/// gets a distinct visual treatment; deltas accumulate into the active
/// assistant bubble. P4 bar: loading/empty/error states, cancel button during
/// streaming, keyboard shortcut, a11y labels, tokens-only styling.
public struct ChatStreamView: View {
    @Bindable private var model: ChatStreamModel

    /// Models available for selection in the toolbar Picker.
    private let availableModels: [DokkModel]

    public init(model: ChatStreamModel, availableModels: [DokkModel] = []) {
        self.model = model
        self.availableModels = availableModels
    }

    public var body: some View {
        VStack(spacing: 0) {
            ScrollViewReader { proxy in
                ScrollView {
                    contentView
                }
                .background(DokkTheme.Palette.background)
                .onChange(of: model.items.count) {
                    if let last = model.items.last {
                        withAnimation {
                            proxy.scrollTo(last.id, anchor: .bottom)
                        }
                    }
                }
            }

            composerBar
                .background(DokkTheme.Palette.surface)
                .overlay(alignment: .top) {
                    Rectangle()
                        .fill(DokkTheme.Palette.border)
                        .frame(height: 1)
                }
        }
        .navigationTitle(model.title.isEmpty ? "Chat" : model.title)
        .toolbar { toolbarContent }
        .onDisappear { model.cancelStream() }
    }

    // MARK: - Toolbar

    @ToolbarContentBuilder
    private var toolbarContent: some ToolbarContent {
        if !availableModels.isEmpty {
            ToolbarItem(placement: .automatic) {
                Picker("Model", selection: $model.activeModelId) {
                    ForEach(availableModels) { m in
                        Text(m.name).tag(m.id)
                    }
                }
                .pickerStyle(.menu)
                .accessibilityLabel("Select model")
            }
        }
    }

    // MARK: - Content

    @ViewBuilder
    private var contentView: some View {
        switch model.state {
        case .idle:
            emptyState

        case .loading:
            ProgressView("Loading conversation…")
                .controlSize(.regular)
                .frame(maxWidth: .infinity, alignment: .center)
                .padding(.vertical, DokkTheme.Spacing.xl)

        case .ready where model.items.isEmpty:
            emptyState

        case .ready, .streaming:
            LazyVStack(alignment: .leading, spacing: DokkTheme.Spacing.md) {
                ForEach(model.items) { item in
                    streamItemView(item)
                }
            }
            .padding(.vertical, DokkTheme.Spacing.lg)

        case .error(let message):
            VStack(spacing: DokkTheme.Spacing.sm) {
                Label {
                    Text("Something went wrong")
                        .font(.dokkHeadline)
                        .foregroundStyle(DokkTheme.Palette.text)
                } icon: {
                    Image(systemName: "exclamationmark.triangle.fill")
                        .foregroundStyle(DokkTheme.Palette.accent)
                }
                Text(message)
                    .font(.dokkBody)
                    .foregroundStyle(DokkTheme.Palette.textSecondary)
            }
            .frame(maxWidth: .infinity, alignment: .center)
            .padding(.vertical, DokkTheme.Spacing.xl)
        }
    }

    private var emptyState: some View {
        VStack(spacing: DokkTheme.Spacing.xs) {
            Text("New conversation")
                .font(.dokkHeadline)
                .foregroundStyle(DokkTheme.Palette.text)
            Text("Type a message below to start.")
                .font(.dokkBody)
                .foregroundStyle(DokkTheme.Palette.textSecondary)
        }
        .frame(maxWidth: .infinity, alignment: .center)
        .padding(.vertical, DokkTheme.Spacing.xl)
    }

    // MARK: - Item rendering

    @ViewBuilder
    private func streamItemView(_ item: StreamItem) -> some View {
        switch item {
        case .message(let id, let role, let content, let isComplete):
            messageBubble(id: id, role: role, content: content, isComplete: isComplete)

        case .tool(let id, _, let name, let detail, let completed):
            toolRow(id: id, name: name, detail: detail, completed: completed)

        case .citation(let id, _, let title, let url):
            citationRow(id: id, title: title, url: url)

        case .status(let id, _, let text):
            statusRow(id: id, text: text)

        case .streamError(let id, _, let message):
            errorRow(id: id, message: message)
        }
    }

    // MARK: - Bubble

    private var gutterMinLength: CGFloat {
        DokkTheme.Spacing.xxl + DokkTheme.Spacing.lg
    }

    private func messageBubble(
        id _: String, role: StreamItemRole, content: String, isComplete: Bool
    ) -> some View {
        let isUser = role == .user
        let bubbleColor =
            isUser ? DokkTheme.Palette.userBubble : DokkTheme.Palette.assistantBubble
        return HStack(alignment: .bottom, spacing: 0) {
            if isUser { Spacer(minLength: gutterMinLength) }
            VStack(alignment: isUser ? .trailing : .leading, spacing: DokkTheme.Spacing.xs) {
                Text(isUser ? "You" : "Dokk")
                    .font(.dokkCaption)
                    .foregroundStyle(DokkTheme.Palette.textMuted)
                    .padding(.horizontal, DokkTheme.Spacing.sm)

                Text(content)
                    .font(.dokkBody)
                    .foregroundStyle(DokkTheme.Palette.text)
                    .padding(DokkTheme.Spacing.md)
                    .frame(maxWidth: 460, alignment: isUser ? .trailing : .leading)
                    .background(bubbleColor)
                    .clipShape(
                        RoundedRectangle(cornerRadius: DokkTheme.Radius.lg, style: .continuous)
                    )
                    .overlay {
                        RoundedRectangle(cornerRadius: DokkTheme.Radius.lg, style: .continuous)
                            .strokeBorder(DokkTheme.Palette.border, lineWidth: 1)
                    }

                if !isUser, !isComplete {
                    HStack(spacing: DokkTheme.Spacing.xs) {
                        ProgressView()
                            .controlSize(.small)
                            .scaleEffect(0.6)
                        Text("streaming…")
                            .font(.dokkCaption)
                            .foregroundStyle(DokkTheme.Palette.textMuted)
                    }
                    .padding(.horizontal, DokkTheme.Spacing.sm)
                }
            }
            if !isUser { Spacer(minLength: gutterMinLength) }
        }
        .padding(.horizontal, DokkTheme.Spacing.lg)
    }

    // MARK: - Tool row

    private func toolRow(id _: String, name: String, detail _: String, completed: Bool) -> some View {
        HStack(spacing: DokkTheme.Spacing.sm) {
            Image(systemName: completed ? "wrench.fill" : "wrench")
                .font(.dokkCaption)
                .foregroundStyle(DokkTheme.Palette.accent)
            Text(name)
                .font(.dokkBodyStrong)
                .foregroundStyle(DokkTheme.Palette.text)
            if !completed {
                ProgressView()
                    .controlSize(.small)
                    .scaleEffect(0.6)
            }
            Spacer()
        }
        .padding(DokkTheme.Spacing.md)
        .background(DokkTheme.Palette.toolEventBackground)
        .clipShape(RoundedRectangle(cornerRadius: DokkTheme.Radius.md, style: .continuous))
        .overlay {
            RoundedRectangle(cornerRadius: DokkTheme.Radius.md, style: .continuous)
                .strokeBorder(DokkTheme.Palette.border, lineWidth: 1)
        }
        .padding(.horizontal, DokkTheme.Spacing.lg + gutterMinLength)
        .accessibilityLabel("Tool \(name) \(completed ? "completed" : "running")")
    }

    // MARK: - Citation row

    private func citationRow(id _: String, title: String, url: String) -> some View {
        HStack(spacing: DokkTheme.Spacing.sm) {
            Image(systemName: "doc.text.magnifyingglass")
                .font(.dokkCaption)
                .foregroundStyle(DokkTheme.Palette.accent)
            VStack(alignment: .leading, spacing: DokkTheme.Spacing.xs) {
                Text(title)
                    .font(.dokkBodyStrong)
                    .foregroundStyle(DokkTheme.Palette.text)
                if !url.isEmpty {
                    Text(url)
                        .font(.dokkCaption)
                        .foregroundStyle(DokkTheme.Palette.textSecondary)
                        .lineLimit(1)
                }
            }
            Spacer()
        }
        .padding(DokkTheme.Spacing.md)
        .background(DokkTheme.Palette.citationBackground)
        .clipShape(RoundedRectangle(cornerRadius: DokkTheme.Radius.md, style: .continuous))
        .overlay {
            RoundedRectangle(cornerRadius: DokkTheme.Radius.md, style: .continuous)
                .strokeBorder(DokkTheme.Palette.border, lineWidth: 1)
        }
        .padding(.horizontal, DokkTheme.Spacing.lg + gutterMinLength)
        .accessibilityLabel("Citation: \(title)")
    }

    // MARK: - Status row

    private func statusRow(id _: String, text: String) -> some View {
        HStack(spacing: DokkTheme.Spacing.xs) {
            Text(text)
                .font(.dokkCaption)
                .foregroundStyle(DokkTheme.Palette.textMuted)
        }
        .padding(.horizontal, DokkTheme.Spacing.sm)
        .frame(maxWidth: .infinity, alignment: .center)
        .accessibilityLabel("Status: \(text)")
    }

    // MARK: - Error row

    private func errorRow(id _: String, message: String) -> some View {
        HStack(spacing: DokkTheme.Spacing.sm) {
            Image(systemName: "exclamationmark.triangle.fill")
                .font(.dokkCaption)
                .foregroundStyle(DokkTheme.Palette.accent)
            Text(message)
                .font(.dokkBody)
                .foregroundStyle(DokkTheme.Palette.text)
            Spacer()
        }
        .padding(DokkTheme.Spacing.md)
        .background(DokkTheme.Palette.toolEventBackground)
        .clipShape(RoundedRectangle(cornerRadius: DokkTheme.Radius.md, style: .continuous))
        .padding(.horizontal, DokkTheme.Spacing.lg + gutterMinLength)
        .accessibilityLabel("Error: \(message)")
    }

    // MARK: - Composer

    private var composerBar: some View {
        let canCompose = model.state != .loading
        return HStack(spacing: DokkTheme.Spacing.sm) {
            TextField("Message Dokk…", text: $model.draft, axis: .vertical)
                .textFieldStyle(.plain)
                .font(.dokkBody)
                .foregroundStyle(DokkTheme.Palette.text)
                .lineLimit(1...4)
                .padding(DokkTheme.Spacing.md)
                .background(DokkTheme.Palette.codeBackground)
                .clipShape(RoundedRectangle(cornerRadius: DokkTheme.Radius.md, style: .continuous))
                .overlay {
                    RoundedRectangle(cornerRadius: DokkTheme.Radius.md, style: .continuous)
                        .strokeBorder(DokkTheme.Palette.border, lineWidth: 1)
                }
                .disabled(!canCompose)
                .onSubmit { submitComposition() }

            if model.state == .streaming {
                Button {
                    model.cancelStream()
                } label: {
                    Image(systemName: "stop.circle.fill")
                        .font(.dokkTitle)
                }
                .buttonStyle(.plain)
                .foregroundStyle(DokkTheme.Palette.accent)
                .accessibilityLabel("Stop streaming")
                .keyboardShortcut(".", modifiers: [.command])
            } else {
                Button {
                    submitComposition()
                } label: {
                    Image(systemName: "arrow.up.circle.fill")
                        .font(.dokkTitle)
                }
                .buttonStyle(.plain)
                .foregroundStyle(DokkTheme.Palette.accent)
                .disabled(!canCompose || model.draft.trimmingCharacters(in: .whitespaces).isEmpty)
                .accessibilityLabel("Send message")
                .keyboardShortcut(.return, modifiers: [.command])
            }
        }
        .padding(DokkTheme.Spacing.md)
    }

    private func submitComposition() {
        let trimmed = model.draft.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty, model.state != .streaming else { return }
        if model.activeChatId != nil {
            model.send(modelId: model.activeModelId)
        } else {
            model.startNewChat(modelId: model.activeModelId)
        }
    }
}
