import SwiftUI

public struct DokkInput: View {
    private let placeholder: String
    @Binding private var text: String
    private let isDisabled: Bool
    private let isInvalid: Bool
    private let axis: Axis
    private let lineLimit: ClosedRange<Int>
    private let accessibilityLabel: String
    #if DEBUG
        @Environment(\.dokkInputGalleryFocus) private var galleryFocus
    #endif

    @FocusState private var isFocused: Bool

    public init(
        _ placeholder: String,
        text: Binding<String>,
        isDisabled: Bool = false,
        isInvalid: Bool = false,
        axis: Axis = .horizontal,
        lineLimit: ClosedRange<Int> = 1...1,
        accessibilityLabel: String? = nil
    ) {
        self.placeholder = placeholder
        self._text = text
        self.isDisabled = isDisabled
        self.isInvalid = isInvalid
        self.axis = axis
        self.lineLimit = lineLimit
        self.accessibilityLabel = accessibilityLabel ?? placeholder
    }

    private var effectiveFocus: Bool {
        #if DEBUG
            if let galleryFocus { return galleryFocus }
        #endif
        return isFocused
    }

    private var borderColor: Color {
        if isInvalid { return ComponentColors.buttonDestructiveBg }
        return effectiveFocus
            ? ComponentColors.inputFocusBorder
            : ComponentColors.inputBorder
    }

    public var body: some View {
        TextField(placeholder, text: $text, axis: axis)
            .textFieldStyle(.plain)
            .font(ComponentTokenResolver.font(Component.Input.font))
            .foregroundStyle(ComponentColors.inputFg)
            .lineLimit(lineLimit)
            .padding(.horizontal, Component.Input.paddingX)
            .frame(minHeight: Component.Input.height)
            .focused($isFocused)
            .disabled(isDisabled)
            .background(ComponentColors.inputBg)
            .clipShape(
                RoundedRectangle(
                    cornerRadius: ComponentTokenResolver.radius(Component.Input.radius),
                    style: .continuous
                )
            )
            .overlay {
                RoundedRectangle(
                    cornerRadius: ComponentTokenResolver.radius(Component.Input.radius),
                    style: .continuous
                )
                .strokeBorder(
                    borderColor,
                    lineWidth: ComponentTokenResolver.borderWidth(Component.Input.border)
                )
            }
            .animation(.dokkGentle, value: effectiveFocus)
            .accessibilityLabel(accessibilityLabel)
    }
}
