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
                .fill(DokkTheme.Palette.border)
                .frame(height: DokkTheme.BorderWidth.thin)
                .padding(.vertical, spaced ? DokkTheme.Spacing.sm : DokkTheme.Spacing.none)
        case .vertical:
            Rectangle()
                .fill(DokkTheme.Palette.border)
                .frame(width: DokkTheme.BorderWidth.thin)
                .padding(.horizontal, spaced ? DokkTheme.Spacing.sm : DokkTheme.Spacing.none)
        }
    }
}
