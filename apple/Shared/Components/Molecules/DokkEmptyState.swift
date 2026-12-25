import SwiftUI

public struct DokkEmptyState: View {
    private let icon: DokkIconName
    private let title: String
    private let message: String
    private let actionLabel: String?
    private let action: (() -> Void)?

    public init(
        icon: DokkIconName,
        title: String,
        message: String,
        actionLabel: String? = nil,
        action: (() -> Void)? = nil
    ) {
        self.icon = icon
        self.title = title
        self.message = message
        self.actionLabel = actionLabel
        self.action = action
    }

    public var body: some View {
        VStack(spacing: Component.EmptyState.gap) {
            DokkIcon(
                icon,
                size: Component.EmptyState.iconSize,
                color: DokkTheme.Palette.accent
            )

            Text(title)
                .font(.dokkHeadline)
                .foregroundStyle(DokkTheme.Palette.text)
                .multilineTextAlignment(.center)

            Text(message)
                .font(.dokkBody)
                .foregroundStyle(DokkTheme.Palette.textSecondary)
                .multilineTextAlignment(.center)
                .padding(.horizontal, DokkTheme.Spacing.md)

            if let actionLabel, let action {
                DokkButton(
                    actionLabel,
                    variant: .secondary,
                    action: action
                )
                .padding(.top, DokkTheme.Spacing.sm)
            }
        }
        .frame(maxWidth: .infinity, alignment: .center)
        .padding(.vertical, DokkTheme.Spacing.xl)
    }
}
