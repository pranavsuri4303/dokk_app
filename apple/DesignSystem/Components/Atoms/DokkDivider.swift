import SwiftUI

public struct DokkDivider: View {
    private let axis: Axis
    private let spaced: Bool

    public init(axis: Axis = .horizontal, spaced: Bool = true) {
        self.axis = axis
        self.spaced = spaced
    }

    public var body: some View {
        switch axis {
        case .horizontal:
            Rectangle()
                .fill(DokkTheme.Palette.surfaceContainerHigh)
                .frame(height: DokkTheme.BorderWidth.hairline)
                .padding(.vertical, spaced ? DokkTheme.Spacing.sm : DokkTheme.Spacing.none)
        case .vertical:
            Rectangle()
                .fill(DokkTheme.Palette.surfaceContainerHigh)
                .frame(width: DokkTheme.BorderWidth.hairline)
                .padding(.horizontal, spaced ? DokkTheme.Spacing.sm : DokkTheme.Spacing.none)
        }
    }
}
