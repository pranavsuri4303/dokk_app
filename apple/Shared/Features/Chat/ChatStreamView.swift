import DokkCore
import DokkDesignSystem
import SwiftUI

public struct ChatStreamView: View {
    @Bindable private var model: ChatStreamModel
    private let availableModels: [DokkModel]
    @State private var columnWidth = DokkTheme.Layout.Content.maxWidth

    public init(model: ChatStreamModel, availableModels: [DokkModel] = []) {
        self.model = model
        self.availableModels = availableModels
    }

    public var body: some View {
        VStack(spacing: DokkTheme.Spacing.none) {
            ScrollViewReader { proxy in
                ScrollView {
                    contentView
                        .frame(maxWidth: ChatFlowMetrics.contentWidth(column: columnWidth))
                        .frame(maxWidth: .infinity)
                        .padding(.horizontal, ChatFlowMetrics.transcriptPadX)
                }
                .background(DokkTheme.Palette.background)
                .onGeometryChange(for: CGFloat.self, of: { $0.size.width }) {
                    columnWidth = $0
                }
                .onChange(of: model.items.count) {
                    if let last = model.items.last {
                        withAnimation { proxy.scrollTo(last.id, anchor: .bottom) }
                    }
                }
            }

            composerBar
                .background(DokkTheme.Palette.background)
        }
        .navigationTitle(model.title.isEmpty ? "Chat" : model.title)
        .toolbar { toolbarContent }
        .onDisappear { model.cancelStream() }
    }

    @ToolbarContentBuilder private var toolbarContent: some ToolbarContent {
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

    @ViewBuilder
    private var contentView: some View {
        switch model.state {
        case .idle:
            emptyState
        case .loading:
            ProgressView("Loading conversation\u{2026}")
                .controlSize(.regular)
                .frame(maxWidth: .infinity, alignment: .center)
                .padding(.vertical, DokkTheme.Spacing.xl)
        case .ready where model.items.isEmpty:
            emptyState
        case .ready, .streaming:
            LazyVStack(alignment: .leading, spacing: DokkTheme.Spacing.none) {
                ForEach(Array(model.items.enumerated()), id: \.element.id) { index, item in
                    streamItemView(item)
                        .padding(.top, flowGap(at: index))
                }
            }
            .padding(.vertical, DokkTheme.Spacing.lg)
        case .error(let message):
            errorState(message)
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

    private func errorState(_ message: String) -> some View {
        VStack(spacing: DokkTheme.Spacing.sm) {
            Label {
                Text("Something went wrong")
                    .font(.dokkHeadline)
                    .foregroundStyle(DokkTheme.Palette.text)
            } icon: {
                DokkIcon(
                    .alertTriangle, size: DokkTheme.IconSize.md,
                    color: DokkTheme.Palette.accent)
            }
            Text(message)
                .font(.dokkBody)
                .foregroundStyle(DokkTheme.Palette.textSecondary)
        }
        .frame(maxWidth: .infinity, alignment: .center)
        .padding(.vertical, DokkTheme.Spacing.xl)
    }

    @ViewBuilder
    private func streamItemView(_ item: StreamItem) -> some View {
        switch item {
        case .message(let id, let role, let content, let isComplete):
            assistantOrUser(id: id, role: role, content: content, isComplete: isComplete)
        case .tool(_, _, let name, let detail, let completed):
            ChatProcessRowMolecule(
                icon: .wrench,
                title: name,
                running: !completed,
                accessibilityLabel: "Tool \(name) \(completed ? "completed" : "running")"
            ) {
                processBody(detail)
            }
        case .citation(_, _, let title, let url):
            ChatProcessRowMolecule(
                icon: .fileText,
                title: title,
                summary: url,
                accessibilityLabel: "Citation: \(title)"
            ) {
                processBody(url.isEmpty ? title : url)
            }
        case .status(_, _, let text):
            Text(text)
                .font(.dokkCaption)
                .foregroundStyle(DokkTheme.Palette.textMuted)
                .frame(maxWidth: .infinity, alignment: .center)
                .accessibilityLabel("Status: \(text)")
        case .streamError(_, _, let message):
            ChatProcessRowMolecule(
                icon: .alertTriangle,
                title: message,
                accessibilityLabel: "Error: \(message)"
            )
        }
    }

    @ViewBuilder
    private func assistantOrUser(
        id: String, role: StreamItemRole, content: String, isComplete: Bool
    ) -> some View {
        let reasoning = model.reasoning(for: id)
        VStack(alignment: .leading, spacing: DokkTheme.Spacing.xs) {
            if role == .assistant && !reasoning.isEmpty {
                ChatThinkRowMolecule(reasoning: reasoning, running: !isComplete)
            }
            ChatBubbleMolecule(role: role, content: content, isComplete: isComplete)
        }
    }

    private func processBody(_ text: String) -> some View {
        Text(text)
            .font(.dokkSubhead)
            .foregroundStyle(DokkTheme.Palette.onSurfaceTertiary)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.leading, Component.ChatProcess.thinkIndent)
            .padding(.vertical, Component.ChatProcess.thinkBodyPadY)
    }

    private func flowGap(at index: Int) -> CGFloat {
        guard index > 0 else { return DokkTheme.Spacing.none }
        let current = model.items[index]
        let previous = model.items[index - 1]
        if isProcess(current) && isProcess(previous) {
            return DokkTheme.Spacing.xs
        }
        return DokkTheme.Spacing.md
    }

    private func isProcess(_ item: StreamItem) -> Bool {
        switch item {
        case .tool, .citation, .status: return true
        case .message: return false
        case .streamError: return true
        }
    }

    private var composerBar: some View {
        ChatComposerMolecule(
            draft: $model.draft,
            canCompose: model.state != .loading,
            isStreaming: model.state == .streaming,
            sendAction: { submitComposition() },
            stopAction: { model.cancelStream() },
            sendLabel: "Send message",
            stopLabel: "Stop streaming",
            sendShortcutKey: .return,
            sendShortcutModifiers: [.command],
            stopShortcutKey: ".",
            stopShortcutModifiers: [.command]
        )
        .frame(maxWidth: ChatFlowMetrics.composerWidth(column: columnWidth))
        .frame(maxWidth: .infinity)
        .padding(.horizontal, DokkTheme.Layout.Composer.sideClearance)
        .padding(.bottom, DokkTheme.Layout.Composer.dockInset)
        .onSubmit { submitComposition() }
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
