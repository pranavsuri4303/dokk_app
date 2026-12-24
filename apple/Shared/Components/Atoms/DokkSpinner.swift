import SwiftUI

public struct DokkSpinner: View {
    private let label: String?
    private let size: ControlSize

    public init(_ label: String? = nil, size: ControlSize = .regular) {
        self.label = label
        self.size = size
    }

    public var body: some View {
        if let label {
            VStack(spacing: DokkTheme.Spacing.sm) {
                ProgressView()
                    .controlSize(size)
                    .tint(DokkTheme.Palette.accent)
                Text(label)
                    .font(.dokkCaption)
                    .foregroundStyle(DokkTheme.Palette.textSecondary)
            }
            .accessibilityLabel(label)
        } else {
            ProgressView()
                .controlSize(size)
                .tint(DokkTheme.Palette.accent)
        }
    }
}
