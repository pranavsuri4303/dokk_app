import SwiftUI

public struct DokkPill: View {
    private let text: String
    private let foreground: Color
    private let height: CGFloat?

    public init(
        _ text: String,
        foreground: Color = DokkTheme.Palette.onSurfaceSecondary,
        height: CGFloat? = nil
    ) {
        self.text = text
        self.foreground = foreground
        self.height = height
    }

    public var body: some View {
        Text(text)
            .font(.dokkSmall)
            .foregroundStyle(foreground)
            .padding(.horizontal, Component.Pill.paddingX)
            .frame(height: height ?? Component.Pill.height)
            .background(DokkTheme.Palette.surfaceRaised)
            .clipShape(Capsule())
            .accessibilityLabel(text)
    }
}
