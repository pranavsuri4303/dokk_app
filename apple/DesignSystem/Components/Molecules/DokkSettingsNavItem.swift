import SwiftUI

public struct DokkSettingsNavItem: View {
    private let title: String
    private let isSelected: Bool
    private let action: () -> Void

    public init(
        _ title: String,
        isSelected: Bool,
        action: @escaping () -> Void
    ) {
        self.title = title
        self.isSelected = isSelected
        self.action = action
    }

    public var body: some View {
        Button(action: action) {
            Text(title)
                .font(.dokkBody)
                .foregroundStyle(
                    isSelected
                        ? DokkTheme.Palette.onSurface
                        : DokkTheme.Palette.onSurfaceSecondary
                )
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, DokkTheme.Spacing.md)
                .frame(minHeight: DokkTheme.Layout.Settings.navItemHeight)
                .background(
                    isSelected
                        ? DokkTheme.Palette.surfaceContainerHigh
                        : DokkTheme.Palette.surfaceContainerLow
                )
                .clipShape(
                    RoundedRectangle(
                        cornerRadius: ComponentTokenResolver.radius(
                            Component.Settings.navRadius),
                        style: ComponentTokenResolver.surfaceCornerStyle
                    )
                )
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(isSelected ? [.isSelected] : [])
        .accessibilityLabel(title)
    }
}
