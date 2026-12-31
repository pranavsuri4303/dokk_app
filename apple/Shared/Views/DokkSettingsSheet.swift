import DokkDesignSystem
import SwiftUI

public struct DokkSettingsSheet: View {
    @Binding private var selectedSectionId: String
    @Binding private var themeId: String
    @Binding private var densityRaw: String
    private let onClose: () -> Void

    public static let themeCatalog: [DokkThemeOption] = [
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

    private static let sections: [DokkSettingsSection] = [
        DokkSettingsSection(
            id: "appearance",
            label: "Appearance",
            description: "Theme and density for this device."
        ),
        DokkSettingsSection(
            id: "providers",
            label: "Providers",
            description: "Provider connections stay in the composition root."
        ),
    ]

    public init(
        selectedSectionId: Binding<String>,
        themeId: Binding<String>,
        densityRaw: Binding<String>,
        onClose: @escaping () -> Void
    ) {
        self._selectedSectionId = selectedSectionId
        self._themeId = themeId
        self._densityRaw = densityRaw
        self.onClose = onClose
    }

    public var body: some View {
        DokkSettingsShell(
            sections: Self.sections,
            selectedId: $selectedSectionId,
            onClose: onClose
        ) {
            if selectedSectionId == "providers" {
                DokkEmptyState(
                    icon: .settings,
                    title: "Providers",
                    message: "Connect providers from the workspace settings flow."
                )
            } else {
                DokkAppearanceSection(
                    themes: Self.themeCatalog,
                    selectedThemeId: themeId,
                    density: DokkDensity(rawValue: densityRaw) ?? .comfortable,
                    onTheme: { themeId = $0 },
                    onDensity: { densityRaw = $0.rawValue }
                )
            }
        }
        .preferredColorScheme(.dark)
    }
}
