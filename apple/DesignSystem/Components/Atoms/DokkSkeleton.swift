import SwiftUI

public struct DokkSkeleton: View {
    private let width: CGFloat?
    private let height: CGFloat

    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var pulsed = false

    public init(
        width: CGFloat? = nil,
        height: CGFloat = DokkTheme.Spacing.md
    ) {
        self.width = width
        self.height = height
    }

    public var body: some View {
        RoundedRectangle(
            cornerRadius: DokkTheme.Radius.sm,
            style: ComponentTokenResolver.surfaceCornerStyle
        )
        .fill(DokkTheme.Palette.surfaceContainerHigh)
        .frame(width: width, height: height)
        .frame(maxWidth: width == nil ? .infinity : nil, alignment: .leading)
        .opacity(pulsed && !reduceMotion ? DokkTheme.Opacity.disabled : 1)
        .accessibilityHidden(true)
        .onAppear {
            guard !reduceMotion else { return }
            withAnimation(
                .easeInOut(
                    duration: DokkTheme.Motion.Duration.extended / 1000
                )
                .repeatForever(autoreverses: true)
            ) {
                pulsed = true
            }
        }
    }
}
