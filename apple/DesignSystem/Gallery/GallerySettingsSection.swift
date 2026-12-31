import SwiftUI

struct GallerySettingsSection: View {
    @State private var sectionId = "appearance"
    @State private var themeId = "zinc"
    @State private var density: DokkDensity = .comfortable

    private let sections: [DokkSettingsSection] = [
        DokkSettingsSection(
            id: "appearance",
            label: "Appearance",
            description: "Theme and density for this device."
        ),
        DokkSettingsSection(
            id: "providers",
            label: "Providers",
            description: "Model providers stay in the composition root."
        ),
    ]

    private let themes: [DokkThemeOption] = [
        DokkThemeOption(id: "zinc", label: "Zinc"),
        DokkThemeOption(id: "oled", label: "OLED"),
        DokkThemeOption(id: "forge", label: "Forge"),
    ]

    var body: some View {
        GallerySection("Settings") {
            DokkSettingsShell(
                sections: sections,
                selectedId: $sectionId,
                onClose: {}
            ) {
                if sectionId == "providers" {
                    DokkEmptyState(
                        icon: .settings,
                        title: "Providers",
                        message: "Provider forms stay outside the design system."
                    )
                } else {
                    DokkAppearanceSection(
                        themes: themes,
                        selectedThemeId: themeId,
                        density: density,
                        onTheme: { themeId = $0 },
                        onDensity: { density = $0 }
                    )
                }
            }
            .frame(
                maxWidth: DokkTheme.Layout.Settings.width,
                minHeight: DokkTheme.Layout.Sidebar.defaultWidth
            )
        }
    }
}
