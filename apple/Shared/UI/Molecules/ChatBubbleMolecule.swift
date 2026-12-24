import SwiftUI

/// A single chat bubble: role label + message content, with optional streaming
/// indicator. All visual values come from DokkTheme tokens. Both the legacy
/// MessageListView and the streaming ChatStreamView use this shared molecule,
/// parameterized by role, content, and completion state.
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

    private var gutterMinLength: CGFloat {
        DokkTheme.Spacing.xxl + DokkTheme.Spacing.lg
    }

    public var body: some View {
        HStack(alignment: .bottom, spacing: DokkTheme.Spacing.none) {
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
                    .frame(
                        // TODO(tokens): request bubbleMaxWidth token
                        maxWidth: 460,
                        alignment: isUser ? .trailing : .leading
                    )
                    .background(
                        isUser
                            ? DokkTheme.Palette.userBubble
                            : DokkTheme.Palette.assistantBubble
                    )
                    .clipShape(
                        RoundedRectangle(
                            cornerRadius: DokkTheme.Radius.lg, style: .continuous)
                    )
                    .overlay {
                        RoundedRectangle(
                            cornerRadius: DokkTheme.Radius.lg, style: .continuous
                        )
                        .strokeBorder(DokkTheme.Palette.border, lineWidth: DokkTheme.BorderWidth.thin)
                    }

                if !isUser && !isComplete {
                    HStack(spacing: DokkTheme.Spacing.xs) {
                        ProgressView()
                            .controlSize(.small)
                            .scaleEffect(0.6)
                        Text("streaming\u{2026}")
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
}
