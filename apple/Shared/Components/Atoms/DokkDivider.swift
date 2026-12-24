import SwiftUI

public struct DokkDivider: View {
    private let axis: Axis

    public init(axis: Axis = .horizontal) {
        self.axis = axis
    }

    public var body: some View {
        switch axis {
        case .horizontal:
            Rectangle()
                .fill(DokkTheme.Palette.border)
                .frame(height: DokkTheme.BorderWidth.thin)
        case .vertical:
            Rectangle()
                .fill(DokkTheme.Palette.border)
                .frame(width: DokkTheme.BorderWidth.thin)
        }
    }
}
