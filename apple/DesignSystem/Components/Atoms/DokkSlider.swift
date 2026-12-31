import SwiftUI

public struct DokkSlider: View {
    @Binding private var value: Double
    private let range: ClosedRange<Double>
    private let step: Double?
    private let isDisabled: Bool
    private let accessibilityLabel: String

    public init(
        value: Binding<Double>,
        in range: ClosedRange<Double> = 0...1,
        step: Double? = nil,
        isDisabled: Bool = false,
        accessibilityLabel: String
    ) {
        self._value = value
        self.range = range
        self.step = step
        self.isDisabled = isDisabled
        self.accessibilityLabel = accessibilityLabel
    }

    public var body: some View {
        Group {
            if let step {
                Slider(value: $value, in: range, step: step)
            } else {
                Slider(value: $value, in: range)
            }
        }
        .tint(DokkTheme.Palette.accent)
        .disabled(isDisabled)
        .opacity(isDisabled ? DokkTheme.Opacity.disabled : 1)
        .accessibilityLabel(accessibilityLabel)
        .accessibilityValue(String(format: "%.2f", value))
    }
}
