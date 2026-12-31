import SwiftUI

struct DokkButtonStyle: PrimitiveButtonStyle {
    let variant: DokkButtonVariant
    @Binding var isHovering: Bool
    let isLoading: Bool
    @Environment(\.dokkButtonGalleryState) private var galleryState
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.isEnabled) private var isEnabled
    @State private var isPressed = false

    private var effectiveHovering: Bool {
        if galleryState == .hover { return true }
        return isHovering
    }

    private var effectivePressed: Bool {
        if galleryState == .pressed { return true }
        return isPressed
    }

    /// Loading keeps the variant's normal palette; only user-disabled dims.
    private var isDimmed: Bool { !isEnabled && !isLoading }

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .foregroundStyle(foregroundColor(configuration: configuration))
            .background(background(for: configuration))
            .clipShape(
                RoundedRectangle(
                    cornerRadius: ComponentTokenResolver.radius(Component.Button.radius),
                    style: ComponentTokenResolver.surfaceCornerStyle
                )
            )
            .overlay {
                if variant == .secondary {
                    RoundedRectangle(
                        cornerRadius: ComponentTokenResolver.radius(Component.Button.radius),
                        style: ComponentTokenResolver.surfaceCornerStyle
                    )
                    .strokeBorder(
                        configuration.role == .destructive
                            ? ComponentColors.buttonSecondaryDisabledFg
                            : ComponentColors.buttonSecondaryBorder,
                        lineWidth: DokkTheme.BorderWidth.hairline
                    )
                }
            }
            .scaleEffect(effectivePressed && !reduceMotion ? 0.97 : 1.0)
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

    private func foregroundColor(configuration: Configuration) -> Color {
        if configuration.role == .destructive {
            return ComponentColors.buttonDestructiveFg
        }
        if isDimmed {
            switch variant {
            case .primary, .destructive:
                return ComponentColors.buttonPrimaryDisabledFg
            case .secondary:
                return ComponentColors.buttonSecondaryDisabledFg
            case .ghost:
                return ComponentColors.buttonGhostDisabledFg
            }
        }
        switch variant {
        case .primary: return ComponentColors.buttonPrimaryFg
        case .secondary: return ComponentColors.buttonSecondaryFg
        case .ghost: return ComponentColors.buttonGhostFg
        case .destructive: return ComponentColors.buttonDestructiveFg
        }
    }

    func background(for configuration: Configuration) -> some View {
        let r = ComponentTokenResolver.radius(Component.Button.radius)
        let rect = RoundedRectangle(
            cornerRadius: r, style: ComponentTokenResolver.surfaceCornerStyle)

        return rect.fill(fillColor(configuration: configuration))
    }

    func fillColor(configuration: Configuration) -> Color {
        if isDimmed {
            switch variant {
            case .primary, .destructive:
                return ComponentColors.buttonPrimaryDisabledBg
            case .secondary:
                return ComponentColors.buttonSecondaryDisabledBg
            case .ghost:
                return ComponentColors.buttonGhostBg
            }
        }
        if configuration.role == .destructive {
            if effectivePressed {
                return ComponentColors.buttonDestructiveActiveBg
            }
            if effectiveHovering {
                return ComponentColors.buttonDestructiveHoverBg
            }
            return ComponentColors.buttonDestructiveBg
        }
        if effectivePressed {
            switch variant {
            case .primary: return ComponentColors.buttonPrimaryActiveBg
            case .secondary: return ComponentColors.buttonSecondaryActiveBg
            case .ghost: return ComponentColors.buttonGhostActiveBg
            case .destructive: return ComponentColors.buttonDestructiveActiveBg
            }
        }
        if effectiveHovering {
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
