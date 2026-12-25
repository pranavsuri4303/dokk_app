import SwiftUI

/// A single chat turn: compact user chip, full-width assistant text, with
/// optional streaming indicator. All visual values come from DokkTheme tokens.
public struct ChatBubbleMolecule: View {
    private let role: StreamItemRole
    private let content: String
    private let isComplete: Bool

    public init(role: StreamItemRole, content: String, isComplete: Bool = true) {
        self.role = role
        self.content = content
        self.isComplete = isComplete
    }

    private var isUser: Bool { role == .user }

    public var body: some View {
        HStack(alignment: .top, spacing: DokkTheme.Spacing.none) {
            if isUser { Spacer(minLength: DokkTheme.Spacing.xxl) }

            VStack(alignment: isUser ? .trailing : .leading, spacing: DokkTheme.Spacing.xs) {
                userOrAssistantText

                if !isUser && !isComplete {
                    HStack(spacing: DokkTheme.Spacing.xs) {
                        ProgressView()
                            .controlSize(.small)
                            .scaleEffect(0.6)
                        Text("streaming\u{2026}")
                            .font(.dokkCaption)
                            .foregroundStyle(DokkTheme.Palette.textMuted)
                    }
                }
            }

            if !isUser { Spacer(minLength: DokkTheme.Spacing.none) }
        }
        .padding(.horizontal, DokkTheme.Spacing.lg)
        .accessibilityElement(children: .combine)
        .accessibilityLabel(isUser ? "You" : "Dokk")
        .accessibilityValue(content)
    }

    @ViewBuilder
    private var userOrAssistantText: some View {
        let text = Text(content)
            .font(.dokkBody)
            .foregroundStyle(DokkTheme.Palette.text)
            .frame(
                maxWidth: isUser ? Component.ChatBubble.maxWidth : .infinity,
                alignment: isUser ? .trailing : .leading
            )

        if isUser {
            text
                .padding(.horizontal, DokkTheme.Spacing.md)
                .padding(.vertical, DokkTheme.Spacing.sm)
                .background(DokkTheme.Palette.userBubble)
                .clipShape(
                    RoundedRectangle(
                        cornerRadius: DokkTheme.Radius.lg, style: .continuous)
                )
        } else {
            text
                .padding(.vertical, DokkTheme.Spacing.xs)
        }
    }
}
