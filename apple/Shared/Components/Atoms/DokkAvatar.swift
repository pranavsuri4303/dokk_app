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
                    .fill(DokkTheme.Palette.toolEventSurface)
                    .frame(width: size * 0.28, height: size * 0.28)
                    .overlay {
                        Circle()
                            .strokeBorder(DokkTheme.Palette.surface, lineWidth: DokkTheme.BorderWidth.thin)
                    }
            }
        }
        .frame(width: size, height: size)
    }
}
