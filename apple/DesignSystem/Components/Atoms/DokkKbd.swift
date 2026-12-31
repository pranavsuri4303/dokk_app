import SwiftUI

public struct DokkKbd: View {
    private let keys: String

    public init(_ keys: String) {
        self.keys = keys
    }

    public var body: some View {
        Text(keys)
            .font(.dokkCaption)
            .foregroundStyle(DokkTheme.Palette.onSurfaceSecondary)
            .padding(.horizontal, DokkTheme.Spacing.xs)
            .padding(.vertical, DokkTheme.Spacing.xs)
            .background(DokkTheme.Palette.surfaceContainerLow)
            .clipShape(
                RoundedRectangle(
                    cornerRadius: DokkTheme.Radius.sm,
                    style: ComponentTokenResolver.surfaceCornerStyle
                )
            )
            .overlay {
                RoundedRectangle(
                    cornerRadius: DokkTheme.Radius.sm,
                    style: ComponentTokenResolver.surfaceCornerStyle
                )
                .strokeBorder(
                    DokkTheme.Palette.outlineVariant,
                    lineWidth: DokkTheme.BorderWidth.hairline
                )
            }
            .accessibilityLabel("keyboard shortcut \(keys)")
    }
}
