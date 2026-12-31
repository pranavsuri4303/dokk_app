import SwiftUI

public struct DokkAvatar: View {
    private let initials: String
    private let size: CGFloat
    private let isOnline: Bool

    public init(initials: String, size: CGFloat = DokkTheme.HitTarget.apple, isOnline: Bool = false) {
        self.initials = String(initials.prefix(2))
        self.size = size
        self.isOnline = isOnline
    }

    public var body: some View {
        ZStack(alignment: .bottomTrailing) {
            Text(initials)
                .font(.dokkBodyStrong)
                .foregroundStyle(DokkTheme.Palette.onAccent)
                .frame(width: size, height: size)
                .background(DokkTheme.Palette.accent)
                .clipShape(Circle())
                .accessibilityLabel("User \(initials)")

            if isOnline {
                Circle()
                    .fill(DokkTheme.Palette.statusSuccessPrimary)
                    .frame(
                        width: Component.StateDot.dot,
                        height: Component.StateDot.dot
                    )
                    .overlay {
                        Circle()
                            .strokeBorder(
                                DokkTheme.Palette.surface,
                                lineWidth: DokkTheme.BorderWidth.hairline
                            )
                    }
            }
        }
        .frame(width: size, height: size)
    }
}
