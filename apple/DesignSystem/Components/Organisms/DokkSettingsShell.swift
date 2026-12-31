import SwiftUI

public struct DokkSettingsShell<Content: View>: View {
    private let sections: [DokkSettingsSection]
    @Binding private var selectedId: String
    private let onClose: () -> Void
    private let content: Content

    public init(
        sections: [DokkSettingsSection],
        selectedId: Binding<String>,
        onClose: @escaping () -> Void,
        @ViewBuilder content: () -> Content
    ) {
        self.sections = sections
        self._selectedId = selectedId
        self.onClose = onClose
        self.content = content()
    }

    public var body: some View {
        HStack(alignment: .top, spacing: DokkTheme.Spacing.md) {
            nav
            main
        }
        .padding(DokkTheme.Spacing.md)
        .frame(
            maxWidth: DokkTheme.Layout.Settings.width,
            maxHeight: DokkTheme.Layout.Settings.height
        )
        .background(ComponentColors.dialogBg)
        .clipShape(
            RoundedRectangle(
                cornerRadius: ComponentTokenResolver.radius(Component.Settings.radius),
                style: ComponentTokenResolver.surfaceCornerStyle
            )
        )
        .overlay {
            RoundedRectangle(
                cornerRadius: ComponentTokenResolver.radius(Component.Settings.radius),
                style: ComponentTokenResolver.surfaceCornerStyle
            )
            .strokeBorder(
                ComponentColors.dialogBorder,
                lineWidth: DokkTheme.BorderWidth.hairline
            )
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Settings")
    }

    private var nav: some View {
        VStack(alignment: .leading, spacing: DokkTheme.Spacing.sm) {
            Text("Settings")
                .font(.dokkCaption)
                .foregroundStyle(DokkTheme.Palette.onSurfaceMuted)
                .textCase(.uppercase)
                .padding(.horizontal, DokkTheme.Spacing.md)
                .padding(.vertical, DokkTheme.Spacing.sm)
            ForEach(sections) { section in
                DokkSettingsNavItem(
                    section.label,
                    isSelected: selectedId == section.id
                ) {
                    selectedId = section.id
                }
            }
            Spacer(minLength: DokkTheme.Spacing.none)
        }
        .padding(DokkTheme.Spacing.sm)
        .frame(width: DokkTheme.Layout.Settings.navWidth, alignment: .topLeading)
        .background(DokkTheme.Palette.surfaceContainerLow)
        .clipShape(
            RoundedRectangle(
                cornerRadius: ComponentTokenResolver.radius(Component.Settings.navRadius),
                style: ComponentTokenResolver.surfaceCornerStyle
            )
        )
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Settings sections")
    }

    private var main: some View {
        VStack(alignment: .leading, spacing: DokkTheme.Spacing.md) {
            HStack(alignment: .top, spacing: DokkTheme.Spacing.md) {
                VStack(alignment: .leading, spacing: DokkTheme.Spacing.xs) {
                    Text(activeSection?.label ?? "Settings")
                        .font(.dokkHeadline)
                        .foregroundStyle(DokkTheme.Palette.onSurface)
                    if let description = activeSection?.description {
                        Text(description)
                            .font(.dokkBody)
                            .foregroundStyle(DokkTheme.Palette.onSurfaceSecondary)
                    }
                }
                Spacer(minLength: DokkTheme.Spacing.sm)
                Button(action: onClose) {
                    DokkIcon(
                        .x,
                        size: DokkTheme.IconSize.sm,
                        color: DokkTheme.Palette.onSurface
                    )
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Close settings")
            }
            ScrollView {
                content
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }

    private var activeSection: DokkSettingsSection? {
        sections.first(where: { $0.id == selectedId }) ?? sections.first
    }
}
