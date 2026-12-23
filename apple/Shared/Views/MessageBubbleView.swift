import SwiftUI

/// A single chat message rendered as a role-colored bubble. All visual values
/// come from DokkTheme tokens.
public struct MessageBubbleView: View {
    private let message: DokkMessage

    public init(message: DokkMessage) {
        self.message = message
    }

    private var isUser: Bool { message.role == "user" }

    public var body: some View {
        HStack(alignment: .bottom, spacing: 0) {
            if isUser { Spacer(minLength: 48) }
            VStack(alignment: isUser ? .trailing : .leading, spacing: DokkTheme.Spacing.xs) {
                Text(isUser ? "You" : "Dokk")
                    .font(.dokkCaption)
                    .foregroundStyle(DokkTheme.Palette.textMuted)
                    .padding(.horizontal, DokkTheme.Spacing.sm)

                Text(message.content)
                    .font(.dokkBody)
                    .foregroundStyle(DokkTheme.Palette.text)
                    .padding(DokkTheme.Spacing.md)
                    .frame(maxWidth: 460, alignment: isUser ? .trailing : .leading)
                    .background(isUser ? DokkTheme.Palette.userBubble : DokkTheme.Palette.assistantBubble)
                    .clipShape(RoundedRectangle(cornerRadius: DokkTheme.Radius.lg, style: .continuous))
                    .overlay(
                        RoundedRectangle(cornerRadius: DokkTheme.Radius.lg, style: .continuous)
                            .strokeBorder(DokkTheme.Palette.border, lineWidth: 1)
                    )
            }
            if !isUser { Spacer(minLength: 48) }
        }
        .padding(.horizontal, DokkTheme.Spacing.lg)
    }
}
