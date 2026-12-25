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
            .font(.dokkCaption)
            .foregroundStyle(foregroundColor)
            .padding(.horizontal, DokkTheme.Spacing.sm)
            .padding(.vertical, DokkTheme.Spacing.xs)
            .background(backgroundColor)
            .clipShape(
                RoundedRectangle(
                    cornerRadius: DokkTheme.Radius.sm,
                    style: .continuous
                )
            )
            .accessibilityLabel(text)
    }

    private var foregroundColor: Color {
        switch variant {
        case .neutral: return DokkTheme.Palette.onSurfaceSecondary
        case .accent: return DokkTheme.Palette.onAccent
        case .success: return DokkTheme.Palette.text
        case .warning: return DokkTheme.Palette.onBackground
        case .error: return ComponentColors.buttonDestructiveFg
        }
    }

    private var backgroundColor: Color {
        switch variant {
        case .neutral: return DokkTheme.Palette.surfaceContainerHigh
        case .accent: return DokkTheme.Palette.accent
        case .success: return DokkTheme.Palette.toolEventSurface
        case .warning: return DokkTheme.Palette.citationSurface
        case .error: return ComponentColors.buttonDestructiveBg
        }
    }
}
