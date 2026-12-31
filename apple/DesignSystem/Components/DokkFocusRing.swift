import SwiftUI

struct DokkFocusRing: ViewModifier {
    var isFocused: Bool
    var cornerRadius: CGFloat
    var cornerStyle: RoundedCornerStyle = ComponentTokenResolver.surfaceCornerStyle

    func body(content: Content) -> some View {
        content.overlay {
            if isFocused {
                RoundedRectangle(cornerRadius: cornerRadius, style: cornerStyle)
                    .strokeBorder(
                        DokkTheme.Palette.focusRing,
                        lineWidth: DokkTheme.BorderWidth.focusRing
                    )
            }
        }
    }
}

extension View {
    func dokkFocusRing(
        _ isFocused: Bool,
        cornerRadius: CGFloat,
        cornerStyle: RoundedCornerStyle = ComponentTokenResolver.surfaceCornerStyle
    ) -> some View {
        modifier(
            DokkFocusRing(
                isFocused: isFocused,
                cornerRadius: cornerRadius,
                cornerStyle: cornerStyle
            )
        )
    }
}
