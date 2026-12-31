import SwiftUI

public struct DokkInput: View {
    private let placeholder: String
    @Binding private var text: String
    private let size: DokkControlSize
    private let isDisabled: Bool
    private let isInvalid: Bool
    private let axis: Axis
    private let lineLimit: ClosedRange<Int>
    private let accessibilityLabel: String
    @Environment(\.dokkInputGalleryFocus) private var galleryFocus

    @FocusState private var isFocused: Bool

    public init(
        _ placeholder: String,
        text: Binding<String>,
        size: DokkControlSize = .default,
        isDisabled: Bool = false,
        isInvalid: Bool = false,
        axis: Axis = .horizontal,
        lineLimit: ClosedRange<Int> = 1...1,
        accessibilityLabel: String? = nil
    ) {
        self.placeholder = placeholder
        self._text = text
        self.size = size
        self.isDisabled = isDisabled
        self.isInvalid = isInvalid
        self.axis = axis
        self.lineLimit = lineLimit
        self.accessibilityLabel = accessibilityLabel ?? placeholder
    }

    private var effectiveFocus: Bool {
        if let galleryFocus { return galleryFocus }
        return isFocused
    }

    private var usesInputAnatomy: Bool { size == .default }

    private var fieldHeight: CGFloat {
        usesInputAnatomy ? Component.Input.height : size.spec.height
    }

    private var fieldPaddingX: CGFloat {
        usesInputAnatomy ? Component.Input.paddingX : size.spec.paddingX
    }

    private var fieldFont: Font {
        usesInputAnatomy
            ? ComponentTokenResolver.font(Component.Input.font)
            : ComponentTokenResolver.font(size.spec.font)
    }

    private var cornerRadius: CGFloat {
        ComponentTokenResolver.radius(Component.Input.radius)
    }

    private var borderColor: Color {
        if isInvalid { return DokkTheme.Palette.onStatusDanger }
        return effectiveFocus
            ? ComponentColors.inputFocusBorder
            : ComponentColors.inputBorder
    }

    public var body: some View {
        TextField(placeholder, text: $text, axis: axis)
            .textFieldStyle(.plain)
            .font(fieldFont)
            .foregroundStyle(ComponentColors.inputFg)
            .lineLimit(lineLimit)
            .padding(.horizontal, fieldPaddingX)
            .frame(minHeight: fieldHeight)
            .focused($isFocused)
            .disabled(isDisabled)
            .opacity(isDisabled ? DokkTheme.Opacity.disabled : 1)
            .background(ComponentColors.inputBg)
            .clipShape(
                RoundedRectangle(
                    cornerRadius: cornerRadius,
                    style: ComponentTokenResolver.surfaceCornerStyle
                )
            )
            .overlay {
                RoundedRectangle(
                    cornerRadius: cornerRadius,
                    style: ComponentTokenResolver.surfaceCornerStyle
                )
                .strokeBorder(
                    borderColor,
                    lineWidth: ComponentTokenResolver.borderWidth(Component.Input.border)
                )
            }
            .dokkFocusRing(effectiveFocus, cornerRadius: cornerRadius)
            .animation(.dokkGentle, value: effectiveFocus)
            .accessibilityLabel(accessibilityLabel)
    }
}
