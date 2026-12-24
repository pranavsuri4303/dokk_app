import SwiftUI

struct DokkButtonStyle: PrimitiveButtonStyle {
    let variant: DokkButtonVariant
    @Binding var isHovering: Bool
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var isPressed = false

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .foregroundStyle(
                configuration.role == .destructive
                    ? ComponentColors.buttonDestructiveFg
                    : (variant == .primary
                        ? ComponentColors.buttonPrimaryFg
                        : ComponentColors.buttonSecondaryFg)
            )
            .background(background(for: configuration))
            .clipShape(
                RoundedRectangle(
                    cornerRadius: ComponentTokenResolver.radius(Component.Button.radius),
                    style: .continuous
                )
            )
            .overlay {
                if variant == .secondary {
                    RoundedRectangle(
                        cornerRadius: ComponentTokenResolver.radius(Component.Button.radius),
                        style: .continuous
                    )
                    .strokeBorder(
                        configuration.role == .destructive
                            ? ComponentColors.buttonSecondaryDisabledFg
                            : ComponentColors.buttonSecondaryBorder,
                        lineWidth: DokkTheme.BorderWidth.thin
                    )
                }
            }
            .scaleEffect(isPressed && !reduceMotion ? 0.97 : 1.0)
            .animation(
                reduceMotion
                    ? .easeInOut(duration: DokkTheme.Motion.Duration.short / 1000)
                    : .dokkSnappy,
                value: isPressed
            )
            ._pressAction { pressed in
                isPressed = pressed
            }
            .simultaneousGesture(
                TapGesture().onEnded {
                    configuration.trigger()
                }
            )
    }

    func background(for configuration: Configuration) -> some View {
        let r = ComponentTokenResolver.radius(Component.Button.radius)
        let rect = RoundedRectangle(cornerRadius: r, style: .continuous)

        return rect.fill(fillColor(configuration: configuration))
    }

    func fillColor(configuration: Configuration) -> Color {
        if configuration.role == .destructive {
            if isPressed {
                return ComponentColors.buttonDestructiveActiveBg
            }
            if isHovering {
                return ComponentColors.buttonDestructiveHoverBg
            }
            return ComponentColors.buttonDestructiveBg
        }
        if isPressed {
            switch variant {
            case .primary: return ComponentColors.buttonPrimaryActiveBg
            case .secondary: return ComponentColors.buttonSecondaryActiveBg
            case .ghost: return ComponentColors.buttonGhostActiveBg
            case .destructive: return ComponentColors.buttonDestructiveActiveBg
            }
        }
        if isHovering {
            switch variant {
            case .primary: return ComponentColors.buttonPrimaryHoverBg
            case .secondary: return ComponentColors.buttonSecondaryHoverBg
            case .ghost: return ComponentColors.buttonGhostHoverBg
            case .destructive: return ComponentColors.buttonDestructiveHoverBg
            }
        }
        switch variant {
        case .primary: return ComponentColors.buttonPrimaryBg
        case .secondary: return ComponentColors.buttonSecondaryBg
        case .ghost: return ComponentColors.buttonGhostBg
        case .destructive: return ComponentColors.buttonDestructiveBg
        }
    }
}

extension View {
    func _pressAction(_ action: @escaping (Bool) -> Void) -> some View {
        self.simultaneousGesture(
            DragGesture(minimumDistance: 0)
                .onChanged { _ in action(true) }
                .onEnded { _ in action(false) }
        )
    }
}
