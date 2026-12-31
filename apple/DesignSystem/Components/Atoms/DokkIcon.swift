import SwiftUI

public struct DokkIcon: View {
    private let name: DokkIconName
    private let size: CGFloat
    private let color: Color?

    public init(
        _ name: DokkIconName,
        size: CGFloat = DokkTheme.IconSize.sm,
        color: Color? = nil
    ) {
        self.name = name
        self.size = size
        self.color = color
    }

    public var body: some View {
        let glyph = DokkLucideShape(nodes: DokkIconCatalog.nodes(for: name))
            .stroke(
                style: StrokeStyle(
                    lineWidth: size * 2 / 24,
                    lineCap: .round,
                    lineJoin: .round
                )
            )
            .frame(width: size, height: size)
            .accessibilityHidden(true)

        if let color {
            glyph.foregroundStyle(color)
        } else {
            glyph
        }
    }
}
