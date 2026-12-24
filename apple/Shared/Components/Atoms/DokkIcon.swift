import SwiftUI

public struct DokkIcon: View {
    private let systemName: String
    private let size: CGFloat
    private let color: Color?

    public init(
        _ systemName: String,
        size: CGFloat = DokkTheme.IconSize.md,
        color: Color? = nil
    ) {
        self.systemName = systemName
        self.size = size
        self.color = color
    }

    public var body: some View {
        Image(systemName: systemName)
            .font(.system(size: size))
            .foregroundStyle(
                color ?? DokkTheme.Palette.onSurfaceSecondary
            )
    }
}
