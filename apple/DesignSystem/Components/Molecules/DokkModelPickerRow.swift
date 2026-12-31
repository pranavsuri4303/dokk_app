import SwiftUI

struct DokkModelPickerRow: View {
    let model: DokkModelOption
    let selected: Bool
    let highlighted: Bool
    let showProvider: Bool
    let onSelect: () -> Void

    var body: some View {
        Button(action: onSelect) {
            HStack(spacing: DokkTheme.Spacing.sm) {
                Text(model.displayName)
                    .font(.dokkSubhead)
                    .foregroundStyle(DokkTheme.Palette.onSurface)
                    .lineLimit(1)
                if showProvider {
                    Text(DokkModelGrouping.providerLabel(for: DokkModelGrouping.providerKey(for: model.id)))
                        .font(.dokkCaption)
                        .foregroundStyle(DokkTheme.Palette.onSurfaceMuted)
                        .lineLimit(1)
                }
                Spacer(minLength: DokkTheme.Spacing.sm)
                if selected {
                    DokkIcon(
                        .check,
                        size: Component.Menu.iconSize,
                        color: DokkTheme.Palette.onSurface
                    )
                }
            }
            .padding(.horizontal, Component.Menu.itemPaddingX)
            .frame(minHeight: DokkTheme.Spacing.xl)
            .background(rowBackground)
            .clipShape(
                RoundedRectangle(
                    cornerRadius: ComponentTokenResolver.radius(Component.Menu.itemRadius),
                    style: ComponentTokenResolver.surfaceCornerStyle
                )
            )
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(selected ? [.isSelected] : [])
        .accessibilityLabel(model.displayName)
    }

    private var rowBackground: Color {
        if selected {
            return DokkTheme.Palette.surfaceContainerHighest
        }
        if highlighted {
            return DokkTheme.Palette.surfaceContainerHigh
        }
        return ComponentColors.menuBg
    }
}
