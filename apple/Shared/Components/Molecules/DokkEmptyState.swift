import SwiftUI

public struct DokkEmptyState: View {
    private let systemImage: String
    private let title: String
    private let message: String
    private let actionLabel: String?
    private let action: (() -> Void)?

    public init(
        systemImage: String,
        title: String,
        message: String,
        actionLabel: String? = nil,
        action: (() -> Void)? = nil
    ) {
        self.systemImage = systemImage
        self.title = title
        self.message = message
        self.actionLabel = actionLabel
        self.action = action
    }

    public var body: some View {
        VStack(spacing: Component.EmptyState.gap) {
            Image(systemName: systemImage)
                .font(.system(size: Component.EmptyState.iconSize))
                .foregroundStyle(DokkTheme.Palette.accent)
                .accessibilityHidden(true)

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
