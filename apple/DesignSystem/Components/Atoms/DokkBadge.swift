import SwiftUI

public struct DokkBadge: View {
    private let text: String
    private let variant: BadgeVariant

    public enum BadgeVariant {
        case neutral
        case accent
        case success
        case warning
        case error
    }

    public init(_ text: String, variant: BadgeVariant = .neutral) {
        self.text = text
        self.variant = variant
    }

    public var body: some View {
        Text(text)
            .font(.dokkBadge)
            .foregroundStyle(foregroundColor)
            .padding(.horizontal, Component.Badge.paddingX)
            .padding(.vertical, Component.Badge.paddingY)
            .background(backgroundColor)
            .clipShape(Capsule())
            .accessibilityLabel(text)
    }

    private var foregroundColor: Color {
        switch variant {
        case .neutral: return DokkTheme.Palette.onSurfaceSecondary
        case .accent: return DokkTheme.Palette.onAccent
        case .success: return DokkTheme.Palette.onStatusSuccess
        case .warning: return DokkTheme.Palette.onStatusWarn
        case .error: return DokkTheme.Palette.onStatusDanger
        }
    }

    private var backgroundColor: Color {
        switch variant {
        case .neutral: return DokkTheme.Palette.surfaceContainerHigh
        case .accent: return DokkTheme.Palette.accent
        case .success: return DokkTheme.Palette.statusSuccess
        case .warning: return DokkTheme.Palette.statusWarn
        case .error: return DokkTheme.Palette.statusDanger
        }
    }
}
