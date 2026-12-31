import SwiftUI

public struct DokkRadio: View {
    private let label: String
    private let isSelected: Bool
    private let isDisabled: Bool
    private let size: DokkControlSize
    private let action: () -> Void

    public init(
        _ label: String,
        isSelected: Bool,
        isDisabled: Bool = false,
        size: DokkControlSize = .default,
        action: @escaping () -> Void
    ) {
        self.label = label
        self.isSelected = isSelected
        self.isDisabled = isDisabled
        self.size = size
        self.action = action
    }

    private var radioSize: CGFloat { size.spec.icon }
    private var dotSize: CGFloat { DokkTheme.Spacing.sm }

    private var ringColor: Color {
        if isDisabled { return DokkTheme.Palette.outlineVariant }
        return isSelected ? DokkTheme.Palette.accent : DokkTheme.Palette.outline
    }

    private var dotColor: Color {
        isDisabled ? DokkTheme.Palette.outlineVariant : DokkTheme.Palette.accent
    }

    private var labelColor: Color {
        isDisabled ? DokkTheme.Palette.onSurfaceMuted : DokkTheme.Palette.onBackground
    }

    public var body: some View {
        Button(action: action) {
            HStack(spacing: DokkTheme.Spacing.sm) {
                ZStack {
                    Circle()
                        .strokeBorder(ringColor, lineWidth: DokkTheme.BorderWidth.hairline)
                        .frame(width: radioSize, height: radioSize)
                    if isSelected {
                        Circle()
                            .fill(dotColor)
                            .frame(width: dotSize, height: dotSize)
                    }
                }
                Text(label)
                    .font(ComponentTokenResolver.font(size.spec.font))
                    .foregroundStyle(labelColor)
                    .lineLimit(1)
            }
            .padding(.vertical, size.spec.paddingY)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(isDisabled)
        .accessibilityAddTraits(.isButton)
        .accessibilityValue(isSelected ? "selected" : "unselected")
        .accessibilityLabel(label)
    }
}
