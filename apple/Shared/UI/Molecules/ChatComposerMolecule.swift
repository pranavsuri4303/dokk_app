import SwiftUI

/// A shared composer bar: text field + send/stop button. Both the legacy
/// MessageListView and the streaming ChatStreamView use this molecule,
/// parameterized by draft binding, enabled state, and callbacks.
public struct ChatComposerMolecule: View {
    @Binding private var draft: String
    private let canCompose: Bool
    private let isStreaming: Bool
    private let sendAction: () -> Void
    private let stopAction: () -> Void
    private let sendLabel: String
    private let stopLabel: String

    public init(
        draft: Binding<String>,
        canCompose: Bool,
        isStreaming: Bool,
        sendAction: @escaping () -> Void,
        stopAction: @escaping () -> Void,
        sendLabel: String = "Send",
        stopLabel: String = "Stop"
    ) {
        self._draft = draft
        self.canCompose = canCompose
        self.isStreaming = isStreaming
        self.sendAction = sendAction
        self.stopAction = stopAction
        self.sendLabel = sendLabel
        self.stopLabel = stopLabel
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
                    .strokeBorder(DokkTheme.Palette.border, lineWidth: 1)
                }
                .disabled(!canCompose)

            if isStreaming {
                Button(action: stopAction) {
                    Image(systemName: "stop.circle.fill")
                        .font(.dokkTitle)
                }
                .buttonStyle(.plain)
                .foregroundStyle(DokkTheme.Palette.accent)
                .accessibilityLabel(stopLabel)
            } else {
                Button(action: sendAction) {
                    Image(systemName: "arrow.up.circle.fill")
                        .font(.dokkTitle)
                }
                .buttonStyle(.plain)
                .foregroundStyle(DokkTheme.Palette.accent)
                .disabled(
                    !canCompose
                        || draft.trimmingCharacters(in: .whitespaces).isEmpty
                )
                .accessibilityLabel(sendLabel)
            }
        }
        .padding(DokkTheme.Spacing.md)
    }
}
