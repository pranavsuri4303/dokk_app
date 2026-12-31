import SwiftUI

public struct ChatBubbleMolecule: View {
    private let role: StreamItemRole
    private let content: String
    private let isComplete: Bool
    @State private var columnWidth = DokkTheme.Layout.Content.maxWidth

    public init(role: StreamItemRole, content: String, isComplete: Bool = true) {
        self.role = role
        self.content = content
        self.isComplete = isComplete
    }

    private var isUser: Bool { role == .user }

    public var body: some View {
        Group {
            if isUser {
                userBubble
            } else {
                assistantCanvas
            }
        }
        .frame(maxWidth: .infinity, alignment: isUser ? .trailing : .leading)
        .onGeometryChange(for: CGFloat.self, of: { $0.size.width }) { columnWidth = $0 }
        .accessibilityElement(children: .combine)
        .accessibilityLabel(isUser ? "You" : "Dokk")
        .accessibilityValue(content)
    }

    private var userBubble: some View {
        Text(content)
            .font(.dokkMarkdownBase)
            .lineSpacing(
                ChatFlowMetrics.extraLeading(
                    size: ChatFlowMetrics.bodySize,
                    multiplier: DokkTheme.LineHeight.bodyRelaxed
                )
            )
            .foregroundStyle(DokkTheme.Palette.onUserBubble)
            .multilineTextAlignment(.leading)
            .padding(.horizontal, Component.ChatBubble.paddingX)
            .padding(.vertical, Component.ChatBubble.paddingY)
            .background(DokkTheme.Palette.userBubble)
            .clipShape(
                RoundedRectangle(
                    cornerRadius: ComponentTokenResolver.radius(Component.ChatBubble.radius),
                    style: ComponentTokenResolver.surfaceCornerStyle
                )
            )
            .frame(
                maxWidth: ChatFlowMetrics.bubbleMaxWidth(column: columnWidth),
                alignment: .trailing
            )
    }

    private var assistantCanvas: some View {
        Text(content)
            .font(.dokkMarkdownBase)
            .lineSpacing(
                ChatFlowMetrics.extraLeading(
                    size: ChatFlowMetrics.bodySize,
                    multiplier: DokkTheme.LineHeight.bodyWide
                )
            )
            .foregroundStyle(DokkTheme.Palette.onAssistantBubble)
            .frame(maxWidth: .infinity, alignment: .leading)
            .opacity(isComplete || !content.isEmpty ? 1 : 0)
            .accessibilityHidden(!isComplete && content.isEmpty)
    }
}
