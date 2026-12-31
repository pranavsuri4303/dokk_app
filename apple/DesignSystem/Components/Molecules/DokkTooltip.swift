import SwiftUI

public struct DokkTooltip<Content: View>: View {
    private let text: String
    private let content: Content
    @State private var isVisible = false

    public init(_ text: String, @ViewBuilder content: () -> Content) {
        self.text = text
        self.content = content()
    }

    public var body: some View {
        content
            .overlay(alignment: .top) {
                if isVisible {
                    bubble
                        .alignmentGuide(.top) { dimensions in
                            dimensions[.bottom] + Component.Tooltip.gap
                        }
                }
            }
            .onHover { hovering in
                isVisible = hovering
            }
            .accessibilityHint(text)
    }

    private var bubble: some View {
        Text(text)
            .font(.dokkSubhead)
            .foregroundStyle(ComponentColors.tooltipFg)
            .padding(.horizontal, Component.Tooltip.paddingX)
            .padding(.vertical, Component.Tooltip.paddingY)
            .background(ComponentColors.tooltipBg)
            .clipShape(
                RoundedRectangle(
                    cornerRadius: ComponentTokenResolver.radius(Component.Tooltip.radius),
                    style: ComponentTokenResolver.surfaceCornerStyle
                )
            )
            .allowsHitTesting(false)
    }
}
