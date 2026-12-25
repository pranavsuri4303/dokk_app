#if DEBUG
    import SwiftUI

    struct GalleryBadgeAvatarSection: View {
        var body: some View {
            GallerySection("Badges & Avatars") {
                VStack(alignment: .leading, spacing: DokkTheme.Spacing.md) {
                    HStack(spacing: DokkTheme.Spacing.sm) {
                        DokkBadge("Neutral", variant: .neutral)
                        DokkBadge("Accent", variant: .accent)
                        DokkBadge("Success", variant: .success)
                        DokkBadge("Warning", variant: .warning)
                        DokkBadge("Error", variant: .error)
                    }
                    HStack(spacing: DokkTheme.Spacing.sm) {
                        DokkAvatar(initials: "DK")
                        DokkAvatar(initials: "DK", isOnline: true)
                        DokkAvatar(initials: "AB", size: DokkTheme.IconSize.xl)
                        DokkAvatar(initials: "CD", size: DokkTheme.IconSize.xl, isOnline: true)
                    }
                }
            }
        }
    }
#endif
