import SwiftUI

public struct DokkThemeSwitch: View {
    private let options: [DokkThemeOption]
    private let selectedId: String
    private let isDisabled: Bool
    private let onSelect: (String) -> Void

    public init(
        options: [DokkThemeOption],
        selectedId: String,
        isDisabled: Bool = false,
        onSelect: @escaping (String) -> Void
    ) {
        self.options = options
        self.selectedId = selectedId
        self.isDisabled = isDisabled
        self.onSelect = onSelect
    }

    public var body: some View {
        let spec = DokkControlSize.sm.spec
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: DokkTheme.Spacing.xs) {
                ForEach(options) { option in
                    optionButton(option, spec: spec)
                }
            }
            .padding(DokkTheme.Spacing.xs)
        }
        .background(DokkTheme.Palette.surfaceContainerLow)
        .clipShape(
            RoundedRectangle(
                cornerRadius: DokkTheme.Radius.md,
                style: ComponentTokenResolver.surfaceCornerStyle
            )
        )
        .overlay {
            RoundedRectangle(
                cornerRadius: DokkTheme.Radius.md,
                style: ComponentTokenResolver.surfaceCornerStyle
            )
            .strokeBorder(
                DokkTheme.Palette.surfaceContainerHigh,
                lineWidth: DokkTheme.BorderWidth.hairline
            )
        }
        .disabled(isDisabled)
        .opacity(isDisabled ? DokkTheme.Opacity.disabled : 1)
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Dark theme")
        .accessibilityAddTraits(.isTabBar)
    }

    private func optionButton(
        _ option: DokkThemeOption,
        spec: DokkTheme.ControlSize.Spec
    ) -> some View {
        let selected = option.id == selectedId
        return Button {
            onSelect(option.id)
        } label: {
            Text(option.label)
                .font(selected ? .dokkBodyStrong : .dokkCaption)
                .foregroundStyle(
                    selected
                        ? DokkTheme.Palette.onSurface
                        : DokkTheme.Palette.onSurfaceSecondary
                )
                .padding(.horizontal, spec.paddingX)
                .frame(minHeight: spec.height)
                .background(
                    selected
                        ? DokkTheme.Palette.surfaceRaised
                        : DokkTheme.Palette.surfaceContainerLow
                )
                .clipShape(
                    RoundedRectangle(
                        cornerRadius: DokkTheme.Radius.sm,
                        style: ComponentTokenResolver.surfaceCornerStyle
                    )
                )
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(selected ? [.isSelected] : [])
        .accessibilityLabel(option.label)
    }
}
