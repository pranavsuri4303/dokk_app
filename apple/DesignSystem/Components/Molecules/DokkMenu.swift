import SwiftUI

public struct DokkMenu: View {
    private let items: [DokkMenuItem]
    private let selectedId: String?
    private let onSelect: (String) -> Void

    public init(
        items: [DokkMenuItem],
        selectedId: String? = nil,
        onSelect: @escaping (String) -> Void
    ) {
        self.items = items
        self.selectedId = selectedId
        self.onSelect = onSelect
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: DokkTheme.Spacing.none) {
            ForEach(items) { item in
                menuRow(item)
            }
        }
        .padding(Component.Menu.padding)
        .frame(minWidth: Component.Menu.minWidth, maxWidth: Component.Menu.maxWidth)
        .background(ComponentColors.menuBg)
        .clipShape(
            RoundedRectangle(
                cornerRadius: ComponentTokenResolver.radius(Component.Menu.radius),
                style: ComponentTokenResolver.surfaceCornerStyle
            )
        )
        .overlay {
            RoundedRectangle(
                cornerRadius: ComponentTokenResolver.radius(Component.Menu.radius),
                style: ComponentTokenResolver.surfaceCornerStyle
            )
            .strokeBorder(
                ComponentColors.dialogBorder,
                lineWidth: DokkTheme.BorderWidth.hairline
            )
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Menu")
    }

    private func menuRow(_ item: DokkMenuItem) -> some View {
        let selected = item.id == selectedId
        return Button {
            onSelect(item.id)
        } label: {
            HStack(spacing: Component.Menu.itemGap) {
                if let icon = item.icon {
                    DokkIcon(
                        icon,
                        size: Component.Menu.iconSize,
                        color: item.isDestructive
                            ? DokkTheme.Palette.statusDangerPrimary
                            : ComponentColors.menuFg
                    )
                }
                Text(item.label)
                    .font(.dokkSubhead)
                    .foregroundStyle(
                        item.isDestructive
                            ? DokkTheme.Palette.statusDangerPrimary
                            : ComponentColors.menuFg
                    )
                    .lineLimit(1)
                Spacer(minLength: DokkTheme.Spacing.none)
                if selected {
                    DokkIcon(
                        .check,
                        size: Component.Menu.iconSize,
                        color: ComponentColors.menuFg
                    )
                }
            }
            .padding(.horizontal, Component.Menu.itemPaddingX)
            .padding(.vertical, Component.Menu.itemPaddingY)
            .frame(minHeight: Component.Menu.itemHeight)
            .background(
                selected
                    ? DokkTheme.Palette.surfaceContainerHigh
                    : ComponentColors.menuBg
            )
            .clipShape(
                RoundedRectangle(
                    cornerRadius: ComponentTokenResolver.radius(Component.Menu.itemRadius),
                    style: ComponentTokenResolver.surfaceCornerStyle
                )
            )
        }
        .buttonStyle(.plain)
        .disabled(item.isDisabled)
        .opacity(item.isDisabled ? DokkTheme.Opacity.disabled : 1)
        .accessibilityAddTraits(selected ? [.isSelected] : [])
        .accessibilityLabel(item.label)
    }
}
