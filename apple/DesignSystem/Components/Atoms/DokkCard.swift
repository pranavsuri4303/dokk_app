import SwiftUI

public struct DokkCard<Content: View>: View {
    private let content: Content
    private let padding: CGFloat?

    public init(padding: CGFloat? = nil, @ViewBuilder content: () -> Content) {
        self.content = content()
        self.padding = padding
    }

    public var body: some View {
        content
            .padding(padding ?? Component.Card.padding)
            .background(ComponentColors.cardBg)
            .clipShape(
                RoundedRectangle(
                    cornerRadius: ComponentTokenResolver.radius(Component.Card.radius),
                    style: ComponentTokenResolver.surfaceCornerStyle
                )
            )
            .overlay {
                RoundedRectangle(
                    cornerRadius: ComponentTokenResolver.radius(Component.Card.radius),
                    style: ComponentTokenResolver.surfaceCornerStyle
                )
                .strokeBorder(
                    ComponentColors.cardBorder,
                    lineWidth: DokkTheme.BorderWidth.hairline
                )
            }
    }
}
