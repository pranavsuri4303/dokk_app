import SwiftUI

public enum DokkButtonVariant: Sendable, Hashable, CaseIterable {
    case primary
    case secondary
    case ghost
    case destructive
}

public struct DokkButton: View {
    private let label: String
    private let icon: DokkIconName?
    private let variant: DokkButtonVariant
    private let size: DokkControlSize
    private let action: () -> Void
    private let isDisabled: Bool
    private let isLoading: Bool
    private let shortcut: KeyEquivalent?
    private let shortcutModifiers: EventModifiers
    private let accessibilityLabel: String

    @State private var isHovering = false
    @FocusState private var isFocused: Bool

    public init(
        _ label: String,
        icon: DokkIconName? = nil,
        variant: DokkButtonVariant = .primary,
        size: DokkControlSize = .default,
        isDisabled: Bool = false,
        isLoading: Bool = false,
        shortcut: KeyEquivalent? = nil,
        shortcutModifiers: EventModifiers = [],
        accessibilityLabel: String? = nil,
        action: @escaping () -> Void
    ) {
        self.label = label
        self.icon = icon
        self.variant = variant
        self.size = size
        self.isDisabled = isDisabled
        self.isLoading = isLoading
        self.shortcut = shortcut
        self.shortcutModifiers = shortcutModifiers
        self.accessibilityLabel = accessibilityLabel ?? label
        self.action = action
    }

    public var body: some View {
        let spec = size.spec
        let base = Button(action: action) {
            HStack(spacing: DokkTheme.Spacing.xs) {
                if isLoading {
                    ProgressView()
                        .controlSize(.small)
                        .tint(foregroundColor(state: .normal))
                } else if let icon {
                    DokkIcon(icon, size: spec.icon, color: foregroundColor(state: .normal))
                }
                Text(label)
                    .font(ComponentTokenResolver.font(spec.font))
                    .lineLimit(1)
            }
            .padding(.horizontal, spec.paddingX)
            .padding(.vertical, spec.paddingY)
            .frame(minHeight: spec.height)
            #if os(iOS)
                .frame(minWidth: DokkTheme.HitTarget.apple, minHeight: DokkTheme.HitTarget.apple)
            #endif
        }
        .buttonStyle(
            DokkButtonStyle(
                variant: variant,
                isHovering: $isHovering,
                isLoading: isLoading
            )
        )
        .disabled(isDisabled || isLoading)
        .opacity((isDisabled && !isLoading) ? DokkTheme.Opacity.disabled : 1)
        .focused($isFocused)
        .dokkFocusRing(
            isFocused,
            cornerRadius: ComponentTokenResolver.radius(Component.Button.radius)
        )
        .accessibilityLabel(accessibilityLabel)
        #if os(macOS)
            .onHover { hovering in isHovering = hovering }
        #endif

        if let key = shortcut {
            base.keyboardShortcut(key, modifiers: shortcutModifiers)
        } else {
            base
        }
    }

    func foregroundColor(state: DokkButtonState) -> Color {
        switch state {
        case .disabled:
            switch variant {
            case .primary, .destructive: return ComponentColors.buttonPrimaryDisabledFg
            case .secondary: return ComponentColors.buttonSecondaryDisabledFg
            case .ghost: return ComponentColors.buttonGhostDisabledFg
            }
        case .normal:
            switch variant {
            case .primary: return ComponentColors.buttonPrimaryFg
            case .secondary: return ComponentColors.buttonSecondaryFg
            case .ghost: return ComponentColors.buttonGhostFg
            case .destructive: return ComponentColors.buttonDestructiveFg
            }
        }
    }

    func backgroundFill(state: DokkButtonState) -> Color {
        switch state {
        case .disabled:
            switch variant {
            case .primary, .destructive: return ComponentColors.buttonPrimaryDisabledBg
            case .secondary: return ComponentColors.buttonSecondaryDisabledBg
            case .ghost: return ComponentColors.buttonGhostBg
            }
        case .normal:
            switch variant {
            case .primary: return ComponentColors.buttonPrimaryBg
            case .secondary: return ComponentColors.buttonSecondaryBg
            case .ghost: return ComponentColors.buttonGhostBg
            case .destructive: return ComponentColors.buttonDestructiveBg
            }
        }
    }
}

enum DokkButtonState {
    case normal
    case disabled
}

// DokkButtonStyle + _pressAction extracted to DokkButtonStyle.swift
