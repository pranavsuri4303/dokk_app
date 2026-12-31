import SwiftUI

public struct DokkCode: View {
    private let text: String

    public init(_ text: String) {
        self.text = text
    }

    public var body: some View {
        Text(text)
            .font(.dokkCode)
            .foregroundStyle(DokkTheme.Palette.onCodeSurface)
            .padding(.horizontal, DokkTheme.Spacing.xs)
            .padding(.vertical, DokkTheme.Spacing.xs)
            .background(DokkTheme.Palette.codeSurface)
            .clipShape(
                RoundedRectangle(
                    cornerRadius: DokkTheme.Radius.sm,
                    style: ComponentTokenResolver.surfaceCornerStyle
                )
            )
            .accessibilityLabel("code: \(text)")
    }
}
