import SwiftUI

struct GalleryThemeSection: View {
    @State private var themeId = "zinc"

    private let themes: [DokkThemeOption] = [
        DokkThemeOption(id: "graphite", label: "Graphite"),
        DokkThemeOption(id: "zinc", label: "Zinc"),
        DokkThemeOption(id: "slate", label: "Slate"),
        DokkThemeOption(id: "ember", label: "Ember"),
        DokkThemeOption(id: "tide", label: "Tide"),
        DokkThemeOption(id: "forge", label: "Forge"),
        DokkThemeOption(id: "plum", label: "Plum"),
        DokkThemeOption(id: "harbor", label: "Harbor"),
        DokkThemeOption(id: "ink", label: "Ink"),
        DokkThemeOption(id: "oled", label: "OLED"),
    ]

    var body: some View {
        GallerySection("Theme") {
            VStack(alignment: .leading, spacing: DokkTheme.Spacing.md) {
                DokkThemeSwitch(
                    options: themes,
                    selectedId: themeId,
                    onSelect: { themeId = $0 }
                )
                DokkThemeSwitch(
                    options: themes,
                    selectedId: "zinc",
                    isDisabled: true,
                    onSelect: { _ in }
                )
            }
        }
    }
}
