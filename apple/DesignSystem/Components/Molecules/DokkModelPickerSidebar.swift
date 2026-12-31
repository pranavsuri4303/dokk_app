import SwiftUI

struct DokkModelPickerSidebar: View {
    let providers: [DokkModelProvider]
    let selectedKey: String
    let onSelect: (String) -> Void

    var body: some View {
        ScrollView {
            VStack(spacing: DokkTheme.Spacing.xs) {
                ForEach(providers) { provider in
                    Button {
                        onSelect(provider.key)
                    } label: {
                        Text(String(provider.label.prefix(1)).uppercased())
                            .font(.dokkSubhead)
                            .foregroundStyle(
                                provider.key == selectedKey
                                    ? DokkTheme.Palette.onSurface
                                    : DokkTheme.Palette.onSurfaceSecondary
                            )
                            .frame(maxWidth: .infinity)
                            .frame(minHeight: DokkTheme.Spacing.xl)
                            .background(
                                provider.key == selectedKey
                                    ? DokkTheme.Palette.surfaceContainerHigh
                                    : ComponentColors.menuBg
                            )
                            .clipShape(
                                RoundedRectangle(
                                    cornerRadius: ComponentTokenResolver.radius("md"),
                                    style: ComponentTokenResolver.surfaceCornerStyle
                                )
                            )
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(provider.label)
                    .accessibilityAddTraits(provider.key == selectedKey ? [.isSelected] : [])
                }
            }
            .padding(DokkTheme.Spacing.xs)
        }
        .frame(width: DokkTheme.Spacing.nav)
        .background(DokkTheme.Palette.surfaceContainerLow)
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Providers")
    }
}
