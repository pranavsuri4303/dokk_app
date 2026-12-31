import SwiftUI

public enum DokkDensity: String, CaseIterable, Sendable, Identifiable {
    case compact
    case comfortable

    public var id: String { rawValue }

    public var label: String {
        switch self {
        case .compact: return "Compact"
        case .comfortable: return "Comfortable"
        }
    }
}

public struct DokkAppearanceSection: View {
    private let themes: [DokkThemeOption]
    private let selectedThemeId: String
    private let density: DokkDensity
    private let onTheme: (String) -> Void
    private let onDensity: (DokkDensity) -> Void

    public init(
        themes: [DokkThemeOption],
        selectedThemeId: String,
        density: DokkDensity,
        onTheme: @escaping (String) -> Void,
        onDensity: @escaping (DokkDensity) -> Void
    ) {
        self.themes = themes
        self.selectedThemeId = selectedThemeId
        self.density = density
        self.onTheme = onTheme
        self.onDensity = onDensity
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: DokkTheme.Spacing.lg) {
            DokkSettingsCard(
                title: "Theme",
                lead: "Named dark presets on the Dokk token set. Zinc is the default."
            ) {
                DokkThemeSwitch(
                    options: themes,
                    selectedId: selectedThemeId,
                    onSelect: onTheme
                )
            }
            DokkSettingsCard(
                title: "Density",
                lead: "Compact tightens row heights using design tokens on this device."
            ) {
                HStack(spacing: DokkTheme.Spacing.lg) {
                    ForEach(DokkDensity.allCases) { option in
                        DokkRadio(
                            option.label,
                            isSelected: density == option
                        ) {
                            onDensity(option)
                        }
                    }
                }
                .accessibilityElement(children: .contain)
                .accessibilityLabel("Interface density")
            }
        }
    }
}
