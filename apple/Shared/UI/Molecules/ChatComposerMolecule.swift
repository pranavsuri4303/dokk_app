import SwiftUI

/// A shared composer bar: text field + send/stop button. Both the legacy
/// MessageListView and the streaming ChatStreamView use this molecule,
/// parameterized by draft binding, enabled state, callbacks, and optional
/// keyboard shortcuts (nil = no shortcut, preserving legacy behavior).
public struct ChatComposerMolecule: View {
    @Binding private var draft: String
    private let canCompose: Bool
    private let isStreaming: Bool
    private let sendAction: () -> Void
    private let stopAction: () -> Void
    private let sendLabel: String
    private let stopLabel: String
    private let sendShortcutKey: KeyEquivalent?
    private let sendShortcutModifiers: EventModifiers
    private let stopShortcutKey: KeyEquivalent?
    private let stopShortcutModifiers: EventModifiers

    public init(
        draft: Binding<String>,
        canCompose: Bool,
        isStreaming: Bool,
        sendAction: @escaping () -> Void,
        stopAction: @escaping () -> Void,
        sendLabel: String = "Send",
        stopLabel: String = "Stop",
        sendShortcutKey: KeyEquivalent? = nil,
        sendShortcutModifiers: EventModifiers = [],
        stopShortcutKey: KeyEquivalent? = nil,
        stopShortcutModifiers: EventModifiers = []
    ) {
        self._draft = draft
        self.canCompose = canCompose
        self.isStreaming = isStreaming
        self.sendAction = sendAction
        self.stopAction = stopAction
        self.sendLabel = sendLabel
        self.stopLabel = stopLabel
        self.sendShortcutKey = sendShortcutKey
        self.sendShortcutModifiers = sendShortcutModifiers
        self.stopShortcutKey = stopShortcutKey
        self.stopShortcutModifiers = stopShortcutModifiers
    }

    public var body: some View {
        HStack(spacing: DokkTheme.Spacing.sm) {
            TextField("Message Dokk\u{2026}", text: $draft, axis: .vertical)
                .textFieldStyle(.plain)
                .font(.dokkBody)
                .foregroundStyle(DokkTheme.Palette.text)
                .lineLimit(1...4)
                .padding(DokkTheme.Spacing.md)
                .background(DokkTheme.Palette.codeBackground)
                .clipShape(
                    RoundedRectangle(
                        cornerRadius: DokkTheme.Radius.md, style: .continuous)
                )
                .overlay {
                    RoundedRectangle(
                        cornerRadius: DokkTheme.Radius.md, style: .continuous
                    )
                    .strokeBorder(DokkTheme.Palette.border, lineWidth: DokkTheme.BorderWidth.thin)
                }
                .disabled(!canCompose)

            if isStreaming {
                stopButton
            } else {
                sendButton
            }
        }
        .padding(DokkTheme.Spacing.md)
    }

    @ViewBuilder
    private var stopButton: some View {
        let base = Button(action: stopAction) {
            DokkIcon(.stop, size: DokkTheme.IconSize.lg, color: DokkTheme.Palette.accent)
        }
        .buttonStyle(.plain)
        .foregroundStyle(DokkTheme.Palette.accent)
        .accessibilityLabel(stopLabel)

        if let key = stopShortcutKey {
            base.keyboardShortcut(key, modifiers: stopShortcutModifiers)
        } else {
            base
        }
    }

    @ViewBuilder
    private var sendButton: some View {
        let base = Button(action: sendAction) {
            DokkIcon(.send, size: DokkTheme.IconSize.lg, color: DokkTheme.Palette.accent)
        }
        .buttonStyle(.plain)
        .foregroundStyle(DokkTheme.Palette.accent)
        .disabled(
            !canCompose
                || draft.trimmingCharacters(in: .whitespaces).isEmpty
        )
        .accessibilityLabel(sendLabel)

        if let key = sendShortcutKey {
            base.keyboardShortcut(key, modifiers: sendShortcutModifiers)
        } else {
            base
        }
    }
}
