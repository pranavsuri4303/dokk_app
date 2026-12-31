import SwiftUI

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
        VStack(alignment: .leading, spacing: Component.Composer.gap) {
            draftField
            HStack(spacing: DokkTheme.Spacing.sm) {
                Spacer(minLength: DokkTheme.Spacing.none)
                if isStreaming {
                    stopButton
                } else {
                    sendButton
                }
            }
            .padding(.horizontal, DokkTheme.Spacing.sm)
            .padding(.bottom, DokkTheme.Spacing.sm)
        }
        .padding(.top, Component.Composer.padTop)
        .background(DokkTheme.Palette.surfaceRaised)
        .clipShape(
            RoundedRectangle(
                cornerRadius: ComponentTokenResolver.radius(Component.Composer.radius),
                style: ComponentTokenResolver.surfaceCornerStyle
            )
        )
        .overlay {
            RoundedRectangle(
                cornerRadius: ComponentTokenResolver.radius(Component.Composer.radius),
                style: ComponentTokenResolver.surfaceCornerStyle
            )
            .strokeBorder(
                DokkTheme.Palette.outlineVariant,
                lineWidth: DokkTheme.BorderWidth.hairline
            )
        }
    }

    private var draftField: some View {
        TextField("Message Dokk\u{2026}", text: $draft, axis: .vertical)
            .textFieldStyle(.plain)
            .font(.dokkMarkdownBase)
            .lineSpacing(
                ChatFlowMetrics.extraLeading(
                    size: ChatFlowMetrics.bodySize,
                    multiplier: DokkTheme.LineHeight.bodyWide
                )
            )
            .foregroundStyle(DokkTheme.Palette.text)
            .padding(.top, DokkTheme.Spacing.xs)
            .padding(.trailing, DokkTheme.Spacing.sm)
            .padding(.leading, DokkTheme.Spacing.mdPlus)
            .frame(
                minHeight: Component.Composer.draftMinDocked,
                maxHeight: DokkTheme.Layout.Composer.textMaxHeight,
                alignment: .topLeading
            )
            .disabled(!canCompose)
    }

    @ViewBuilder
    private var stopButton: some View {
        let base = Button(action: stopAction) {
            sendGlyph(.stop, filled: false)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(stopLabel)

        if let key = stopShortcutKey {
            base.keyboardShortcut(key, modifiers: stopShortcutModifiers)
        } else {
            base
        }
    }

    @ViewBuilder
    private var sendButton: some View {
        let enabled =
            canCompose && !draft.trimmingCharacters(in: .whitespaces).isEmpty
        let base = Button(action: sendAction) {
            sendGlyph(.send, filled: true)
        }
        .buttonStyle(.plain)
        .disabled(!enabled)
        .opacity(enabled ? 1 : DokkTheme.Opacity.disabled)
        .accessibilityLabel(sendLabel)

        if let key = sendShortcutKey {
            base.keyboardShortcut(key, modifiers: sendShortcutModifiers)
        } else {
            base
        }
    }

    private func sendGlyph(_ icon: DokkIconName, filled: Bool) -> some View {
        DokkIcon(
            icon,
            size: DokkTheme.IconSize.sm,
            color: filled ? DokkTheme.Palette.onAccent : DokkTheme.Palette.accent
        )
        .frame(width: Component.Composer.send, height: Component.Composer.send)
        .background(filled ? DokkTheme.Palette.accent : DokkTheme.Palette.surfaceContainerHigh)
        .clipShape(Circle())
    }
}
