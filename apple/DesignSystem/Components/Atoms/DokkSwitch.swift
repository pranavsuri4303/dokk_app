import SwiftUI

public struct DokkSwitch: View {
    @Binding private var isOn: Bool
    private let label: String?
    private let isDisabled: Bool
    @FocusState private var isFocused: Bool

    public init(
        isOn: Binding<Bool>,
        label: String? = nil,
        isDisabled: Bool = false
    ) {
        self._isOn = isOn
        self.label = label
        self.isDisabled = isDisabled
    }

    public var body: some View {
        Button {
            isOn.toggle()
        } label: {
            HStack(spacing: DokkTheme.Spacing.sm) {
                track
                if let label {
                    Text(label)
                        .font(.dokkBody)
                        .foregroundStyle(
                            isDisabled
                                ? DokkTheme.Palette.onSurfaceMuted
                                : DokkTheme.Palette.onSurface
                        )
                }
            }
        }
        .buttonStyle(.plain)
        .disabled(isDisabled)
        .opacity(isDisabled ? DokkTheme.Opacity.disabledStrong : 1)
        .focused($isFocused)
        .accessibilityLabel(label ?? "Switch")
        .accessibilityValue(isOn ? "On" : "Off")
        .accessibilityAddTraits(.isButton)
    }

    private var track: some View {
        ZStack(alignment: isOn ? .trailing : .leading) {
            Capsule()
                .fill(isOn ? ComponentColors.switchTrackOn : ComponentColors.switchTrack)
            Circle()
                .fill(ComponentColors.switchThumb)
                .frame(width: Component.Switch.thumb, height: Component.Switch.thumb)
                .padding(Component.Switch.padding)
        }
        .frame(width: Component.Switch.width, height: Component.Switch.height)
        .dokkFocusRing(
            isFocused,
            cornerRadius: DokkTheme.Radius.pill,
            cornerStyle: ComponentTokenResolver.cornerStyle(DokkTheme.CornerShape.round)
        )
        .animation(.dokkSnappy, value: isOn)
    }
}
