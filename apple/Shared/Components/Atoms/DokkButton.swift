import SwiftUI

public enum DokkButtonVariant: Sendable, Hashable, CaseIterable {
    case primary
    case secondary
    case ghost
    case destructive
}

public struct DokkButton: View {
    private let label: String
    private let systemImage: String?
    private let variant: DokkButtonVariant
    private let action: () -> Void
    private let isDisabled: Bool
    private let isLoading: Bool
    private let shortcut: KeyEquivalent?
    private let shortcutModifiers: EventModifiers
    private let accessibilityLabel: String

    @State private var isHovering = false

    public init(
        _ label: String,
        systemImage: String? = nil,
        variant: DokkButtonVariant = .primary,
        isDisabled: Bool = false,
        isLoading: Bool = false,
        shortcut: KeyEquivalent? = nil,
        shortcutModifiers: EventModifiers = [],
        accessibilityLabel: String? = nil,
        action: @escaping () -> Void
    ) {
        self.label = label
        self.systemImage = systemImage
        self.variant = variant
        self.isDisabled = isDisabled
        self.isLoading = isLoading
        self.shortcut = shortcut
        self.shortcutModifiers = shortcutModifiers
        self.accessibilityLabel = accessibilityLabel ?? label
        self.action = action
    }

    public var body: some View {
        let base = Button(action: action) {
            HStack(spacing: DokkTheme.Spacing.xs) {
                if isLoading {
                    ProgressView()
                        .controlSize(.small)
                        .tint(foregroundColor(state: .normal))
                } else if let img = systemImage {
                    Image(systemName: img)
                        .font(ComponentTokenResolver.font(Component.Button.font))
                }
                Text(label)
                    .font(ComponentTokenResolver.font(Component.Button.font))
                    .lineLimit(1)
            }
            .padding(.horizontal, Component.Button.paddingX)
            .padding(.vertical, Component.Button.paddingY)
            .frame(minHeight: Component.Button.height)
            .frame(minWidth: DokkTheme.HitTarget.apple)
        }
        .buttonStyle(
            DokkButtonStyle(
                variant: variant,
                isHovering: $isHovering,
                isLoading: isLoading
            )
        )
        .disabled(isDisabled || isLoading)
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
