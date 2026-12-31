import SwiftUI

public struct DokkSettingsCard<Content: View>: View {
    private let title: String
    private let lead: String?
    private let content: Content

    public init(
        title: String,
        lead: String? = nil,
        @ViewBuilder content: () -> Content
    ) {
        self.title = title
        self.lead = lead
        self.content = content()
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: DokkTheme.Spacing.md) {
            Text(title)
                .font(.dokkTitle)
                .foregroundStyle(DokkTheme.Palette.onSurface)
            if let lead, !lead.isEmpty {
                Text(lead)
                    .font(.dokkBody)
                    .foregroundStyle(DokkTheme.Palette.onSurfaceSecondary)
            }
            content
        }
        .padding(DokkTheme.Spacing.lg)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(ComponentColors.settingsCardBg)
        .clipShape(
            RoundedRectangle(
                cornerRadius: ComponentTokenResolver.radius(
                    Component.Settings.cardRadius),
                style: ComponentTokenResolver.surfaceCornerStyle
            )
        )
        .overlay {
            RoundedRectangle(
                cornerRadius: ComponentTokenResolver.radius(
                    Component.Settings.cardRadius),
                style: ComponentTokenResolver.surfaceCornerStyle
            )
            .strokeBorder(
                ComponentColors.settingsCardBorder,
                lineWidth: DokkTheme.BorderWidth.hairline
            )
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(title)
    }
}
